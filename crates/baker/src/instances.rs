// Read local instance transforms separately from the node hierarchy.
// Keep validation enabled for every other required extension.
use crate::Result;
use glam::{Mat4, Quat, Vec3};
use gltf::accessor::{DataType, Dimensions, Iter};
use serde_json::Value;

pub const EXT: &str = "EXT_mesh_gpu_instancing";

pub fn transforms(doc: &gltf::Document, node: &Value, data: &[u8]) -> Result<Vec<Mat4>> {
    let Some(ext) = node["extensions"].get(EXT) else {
        return Ok(vec![]);
    };
    let attrs = ext["attributes"]
        .as_object()
        .ok_or("Missing instance attributes")?;
    let mut count = None;
    let mut translations = None;
    let mut rotations = None;
    let mut scales = None;
    for (name, index) in attrs {
        let id = index.as_u64().ok_or("Invalid instance accessor")?;
        let a = doc
            .accessors()
            .nth(usize::try_from(id)?)
            .ok_or("Unknown instance accessor")?;
        if a.count() == 0 || *count.get_or_insert(a.count()) != a.count() {
            return Err("Inconsistent instance counts".into());
        }
        match name.as_str() {
            "TRANSLATION" | "SCALE"
                if a.dimensions() == Dimensions::Vec3 && a.data_type() == DataType::F32 =>
            {
                let values =
                    Iter::<[f32; 3]>::new(a, |_| Some(data)).ok_or("Invalid instance vector")?;
                if name == "SCALE" {
                    scales = Some(values)
                } else {
                    translations = Some(values)
                }
            }
            "ROTATION" if a.dimensions() == Dimensions::Vec4 => {
                rotations = Some(rotation(a, data)?)
            }
            _ if name.starts_with('_') => (),
            _ => return Err(format!("Invalid instance attribute {name}").into()),
        }
    }
    compose(
        count.ok_or("Empty instance attributes")?,
        translations,
        rotations,
        scales,
    )
}

fn compose(
    count: usize,
    mut translations: Option<Iter<'_, [f32; 3]>>,
    rotations: Option<Vec<Quat>>,
    mut scales: Option<Iter<'_, [f32; 3]>>,
) -> Result<Vec<Mat4>> {
    let mut out = Vec::new();
    for i in 0..count {
        let vector = |it: &mut Option<Iter<'_, [f32; 3]>>, default| -> Result<Vec3> {
            match it {
                Some(v) => Ok(v.next().ok_or("Short instance vector")?.into()),
                None => Ok(default),
            }
        };
        let q = rotations.as_ref().map_or(Quat::IDENTITY, |v| v[i]);
        out.push(Mat4::from_scale_rotation_translation(
            vector(&mut scales, Vec3::ONE)?,
            q,
            vector(&mut translations, Vec3::ZERO)?,
        ));
    }
    Ok(out)
}

fn rotation(a: gltf::Accessor, data: &[u8]) -> Result<Vec<Quat>> {
    let n = a.count();
    let quats: Vec<_> = match a.data_type() {
        DataType::F32 => Iter::<[f32; 4]>::new(a, |_| Some(data))
            .ok_or("Invalid rotation")?
            .map(Quat::from_array)
            .collect(),
        DataType::I8 if a.normalized() => Iter::<[i8; 4]>::new(a, |_| Some(data))
            .ok_or("Invalid rotation")?
            .map(|q| Quat::from_array(q.map(|x| (x as f32 / 127.).max(-1.))).normalize())
            .collect(),
        DataType::I16 if a.normalized() => Iter::<[i16; 4]>::new(a, |_| Some(data))
            .ok_or("Invalid rotation")?
            .map(|q| Quat::from_array(q.map(|x| (x as f32 / 32767.).max(-1.))).normalize())
            .collect(),
        _ => return Err("Invalid instance rotation type".into()),
    };
    if quats.len() != n
        || quats
            .iter()
            .any(|q| !q.is_finite() || (q.length_squared() - 1.).abs() > 0.001)
    {
        return Err("Invalid instance quaternion".into());
    }
    Ok(quats)
}
