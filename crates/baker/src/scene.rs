// Read a self-contained scene in traversal order.
// Keep material and atlas coordinates separate across chart splits.
use crate::{fixed, instances, Result};
use glam::{Mat4, Vec2, Vec3};
use gltf::{image::Source, mesh::Mode, Node};
use image::RgbImage;
use serde_json::Value;
use std::collections::HashSet;

pub struct Triangle {
    pub probe: Option<usize>,
    pub p: [Vec3; 3],
    pub n: Vec3,
    pub uv: [Vec2; 3],
    pub tex: [Vec2; 3],
    pub color: Vec3,
    pub image: Option<usize>,
}
pub struct Scene {
    pub faces: Vec<Triangle>,
    pub images: Vec<RgbImage>,
    pub pack: bool,
}

struct Loader<'a> {
    file: &'a gltf::Document,
    json: Value,
    data: &'a [u8],
    fixed: bool,
    seen: HashSet<(usize, usize)>,
    owners: Vec<(usize, usize)>,
    blockers: Vec<Triangle>,
}

pub fn load(bytes: &[u8], fixed: bool) -> Result<(Scene, usize)> {
    let glb = gltf::binary::Glb::from_slice(bytes)?;
    let data = glb.bin.as_deref().ok_or("Expected embedded buffer")?;
    let mut model: gltf::json::Root = serde_json::from_slice(&glb.json)?;
    model
        .extensions_required
        .retain(|name| name != instances::EXT);
    let file = gltf::Document::from_json(model)?;
    let mut loader = Loader {
        file: &file,
        json: serde_json::from_slice(&glb.json)?,
        data,
        fixed,
        seen: HashSet::new(),
        owners: vec![],
        blockers: vec![],
    };
    let mut scene = Scene {
        faces: vec![],
        images: vec![],
        pack: false,
    };
    for image in file.images() {
        let Source::View { view, .. } = image.source() else {
            return Err("Expected embedded image".into());
        };
        let bytes = data
            .get(view.offset()..view.offset() + view.length())
            .ok_or("Invalid image range")?;
        scene
            .images
            .push(image::load_from_memory(bytes)?.into_rgb8());
    }
    let root = file
        .default_scene()
        .or_else(|| file.scenes().next())
        .ok_or("Missing scene")?;
    for node in root.nodes() {
        loader.visit(&mut scene, node, Mat4::IDENTITY)?;
    }
    if fixed {
        fixed::validate(&scene.faces, &loader.owners)?;
    }
    let receivers = scene.faces.len();
    scene.faces.extend(loader.blockers);
    Ok((scene, receivers))
}

#[derive(PartialEq)]
enum Role {
    Receiver,
    Probe,
    Blocker,
}

fn role(json: &Value, raw: &Value, key: (usize, usize)) -> Result<Option<Role>> {
    let src = &json["meshes"][key.0]["primitives"][key.1];
    let role = src["extras"]
        .get("lightbakeRole")
        .or_else(|| raw["extras"].get("lightbakeRole"));
    let receiver = match role.map(Value::as_str) {
        None | Some(Some("receiver")) => Role::Receiver,
        Some(Some("probe")) => Role::Probe,
        Some(Some("pass-through")) => return Ok(None),
        Some(Some("blocker")) => Role::Blocker,
        _ => return Err("Invalid lightbakeRole".into()),
    };
    Ok(Some(receiver))
}

fn mark_probes(faces: &mut [Triangle], start: usize) -> Result<()> {
    if faces.len() % 2 != 0 {
        return Err("Expected two triangles per probe quad".into());
    }
    for (i, face) in faces.iter_mut().enumerate() {
        face.probe = Some(start + i / 2 * 2);
    }
    Ok(())
}

impl Loader<'_> {
    fn finish(
        &mut self,
        scene: &mut Scene,
        owner: (usize, usize),
        receiver: bool,
        start: usize,
    ) -> Result<()> {
        if !receiver {
            self.blockers.extend(scene.faces.drain(start..));
        } else if self.fixed {
            if scene.pack {
                return Err(format!(
                    "Missing TEXCOORD_1 at node {} primitive {}",
                    owner.0, owner.1
                )
                .into());
            }
            self.owners.resize(scene.faces.len(), owner);
        }
        Ok(())
    }

    fn visit(&mut self, scene: &mut Scene, node: Node, parent: Mat4) -> Result<()> {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        let raw = &self.json["nodes"][node.index()];
        let copies = instances::transforms(self.file, raw, self.data)?;
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                let key = (mesh.index(), prim.index());
                let Some(role) = role(&self.json, raw, key)? else {
                    continue;
                };
                let receiver = role != Role::Blocker;
                let owner = (node.index(), key.1);
                if receiver && (copies.len() > 1 || !self.seen.insert(key)) {
                    return Err(format!(
                        "node {} primitive {} needs unique TEXCOORD_1 per placement",
                        owner.0, owner.1
                    )
                    .into());
                }
                let start = scene.faces.len();
                if copies.is_empty() {
                    scene.append(prim, world, self.data, receiver)?;
                } else {
                    for m in &copies {
                        scene.append(prim.clone(), world * *m, self.data, receiver)?;
                    }
                }
                if role == Role::Probe {
                    mark_probes(&mut scene.faces[start..], start)?;
                }
                self.finish(scene, owner, receiver, start)?;
            }
        } else if !copies.is_empty() {
            return Err("Instancing requires a mesh".into());
        }
        for child in node.children() {
            self.visit(scene, child, world)?;
        }
        Ok(())
    }
}

impl Scene {
    fn append(
        &mut self,
        prim: gltf::Primitive,
        world: Mat4,
        data: &[u8],
        receiver: bool,
    ) -> Result<()> {
        let material = prim.material().pbr_metallic_roughness();
        let color = Vec3::from_array(material.base_color_factor()[..3].try_into()?);
        let texture = material.base_color_texture();
        let reader = prim.reader(|_| Some(data));
        let verts: Vec<_> = reader
            .read_positions()
            .ok_or("Missing positions")?
            .map(|p| world.transform_point3(p.into()))
            .collect();
        let coords = |k| {
            reader
                .read_tex_coords(k)
                .map(|it| it.into_f32().map(Vec2::from).collect::<Vec<_>>())
        };
        let uv = coords(1);
        self.pack |= receiver && uv.is_none();
        let tex = texture
            .as_ref()
            .map(|t| coords(t.tex_coord()).ok_or("Missing texture coordinates"))
            .transpose()?;
        let ids = triangle_indices(&prim, data, verts.len(), [&uv, &tex])?;
        let sign = world.determinant().signum();
        for i in 2..ids.len() {
            let Some(corners) = indices(prim.mode(), &ids, i) else {
                continue;
            };
            let p = corners.map(|j| verts[j]);
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero() * sign;
            let attr =
                |a: &Option<Vec<Vec2>>| corners.map(|j| a.as_ref().map_or(Vec2::ZERO, |v| v[j]));
            self.faces.push(Triangle {
                probe: None,
                p,
                n,
                uv: attr(&uv),
                tex: attr(&tex),
                color,
                image: texture.as_ref().map(|t| t.texture().source().index()),
            });
        }
        Ok(())
    }

    pub fn albedo(&self, id: usize, u: f32, v: f32) -> Vec3 {
        let t = &self.faces[id];
        let Some(index) = t.image else { return t.color };
        let img = &self.images[index];
        let uv = t.tex[0] * (1. - u - v) + t.tex[1] * u + t.tex[2] * v;
        let pixel = img.get_pixel(
            (uv.x.rem_euclid(1.) * img.width() as f32) as u32 % img.width(),
            (uv.y.rem_euclid(1.) * img.height() as f32) as u32 % img.height(),
        );
        t.color
            * Vec3::from_array(pixel.0.map(|c| {
                let s = c as f32 / 255.;
                if s <= 0.04045 {
                    s / 12.92
                } else {
                    libm::powf((s + 0.055) / 1.055, 2.4)
                }
            }))
    }
}

fn indices(mode: Mode, ids: &[usize], i: usize) -> Option<[usize; 3]> {
    Some(
        match mode {
            Mode::Triangles if i % 3 != 2 => return None,
            Mode::Triangles => [i - 2, i - 1, i],
            Mode::TriangleStrip if i % 2 == 1 => [i - 1, i - 2, i],
            Mode::TriangleStrip => [i - 2, i - 1, i],
            Mode::TriangleFan => [0, i - 1, i],
            _ => unreachable!(),
        }
        .map(|k| ids[k]),
    )
}

fn triangle_indices(
    prim: &gltf::Primitive,
    data: &[u8],
    count: usize,
    coords: [&Option<Vec<Vec2>>; 2],
) -> Result<Vec<usize>> {
    if coords.into_iter().flatten().any(|v| v.len() != count) {
        return Err("Invalid texture coordinate count".into());
    }
    if !matches!(
        prim.mode(),
        Mode::Triangles | Mode::TriangleFan | Mode::TriangleStrip
    ) {
        return Err("Expected triangles".into());
    }
    let ids: Vec<_> = prim
        .reader(|_| Some(data))
        .read_indices()
        .map(|a| a.into_u32().map(|i| i as usize).collect())
        .unwrap_or_else(|| (0..count).collect());
    if ids.iter().any(|&i| i >= count) {
        return Err("Invalid vertex index".into());
    }
    Ok(ids)
}

#[cfg(test)]
mod tests;
