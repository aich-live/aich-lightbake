// Read a self-contained scene in traversal order.
// Keep material and atlas coordinates separate across chart splits.
use crate::Result;
use glam::{Mat4, Vec2, Vec3};
use gltf::{image::Source, mesh::Mode, Node};
use image::RgbImage;

pub struct Triangle {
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

pub fn read(bytes: &[u8]) -> Result<Scene> {
    let file = gltf::Gltf::from_slice(bytes)?;
    let data = file.blob.as_deref().ok_or("Expected embedded buffer")?;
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
        scene.visit(node, Mat4::IDENTITY, data)?;
    }
    Ok(scene)
}

impl Scene {
    fn visit(&mut self, node: Node, parent: Mat4, data: &[u8]) -> Result<()> {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                self.append(prim, world, data)?;
            }
        }
        for child in node.children() {
            self.visit(child, world, data)?;
        }
        Ok(())
    }

    fn append(&mut self, prim: gltf::Primitive, world: Mat4, data: &[u8]) -> Result<()> {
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
        self.pack |= uv.is_none();
        let tex = texture
            .as_ref()
            .map(|t| coords(t.tex_coord()).ok_or("Missing texture coordinates"))
            .transpose()?;
        let ids: Vec<_> = reader
            .read_indices()
            .map(|a| a.into_u32().map(|i| i as usize).collect())
            .unwrap_or_else(|| (0..verts.len()).collect());
        if !matches!(
            prim.mode(),
            Mode::Triangles | Mode::TriangleFan | Mode::TriangleStrip
        ) {
            return Err("Expected triangles".into());
        }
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
