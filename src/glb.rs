//! Hand-written binary glTF (GLB) writer.
//!
//! Internal scene space is x-east / y-north / z-up. glTF is Y-up
//! right-handed, so vertices and normals are baked through the proper
//! rotation `(x, y, z) -> (x, z, -y)` (determinant +1, winding preserved).
//!
//! Colour is baked per-face (three-face shading) into `COLOR_0` as
//! normalized unsigned bytes holding *linear* values converted from the
//! sRGB palette through a 256-entry LUT, with `KHR_materials_unlit` so
//! viewers show the diorama exactly as authored. `NORMAL` is retained
//! for tools that want to relight or outline the mesh.

use crate::json::Value;
use crate::obj;
use crate::scene::{shade, Box3, Rgb, Scene, ALGO_VERSION};

/// sRGB byte -> linear byte LUT (IEC 61966-2-1 transfer function).
fn linear_lut() -> [u8; 256] {
    let mut lut = [0u8; 256];
    for (i, entry) in lut.iter_mut().enumerate() {
        let c = i as f32 / 255.0;
        let linear = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
        *entry = (linear * 255.0).round() as u8;
    }
    lut
}

fn linear_rgb(lut: &[u8; 256], color: Rgb) -> [u8; 3] {
    [
        lut[color[0] as usize],
        lut[color[1] as usize],
        lut[color[2] as usize],
    ]
}

/// One box face: outward normal, four corners (CCW seen from outside),
/// and which of the three baked shades it takes.
struct Face {
    normal: [f32; 3],
    corners: [[f32; 3]; 4],
    shade_idx: usize,
}

fn box_faces(b: &Box3) -> [Face; 6] {
    let [x0, y0, z0] = b.min;
    let [x1, y1, z1] = b.max;
    [
        // +z top
        Face {
            normal: [0.0, 0.0, 1.0],
            corners: [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            shade_idx: 0,
        },
        // -z bottom
        Face {
            normal: [0.0, 0.0, -1.0],
            corners: [[x0, y1, z0], [x1, y1, z0], [x1, y0, z0], [x0, y0, z0]],
            shade_idx: 2,
        },
        // +x
        Face {
            normal: [1.0, 0.0, 0.0],
            corners: [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
            shade_idx: 1,
        },
        // -x
        Face {
            normal: [-1.0, 0.0, 0.0],
            corners: [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
            shade_idx: 2,
        },
        // +y
        Face {
            normal: [0.0, 1.0, 0.0],
            corners: [[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]],
            shade_idx: 2,
        },
        // -y
        Face {
            normal: [0.0, -1.0, 0.0],
            corners: [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
            shade_idx: 1,
        },
    ]
}

/// Bake the axis conversion: internal (x east, y north, z up) to
/// glTF (x east, y up, z south).
fn to_gltf(p: [f32; 3]) -> [f32; 3] {
    [p[0], p[2], -p[1]]
}

fn num(v: f32) -> Value {
    // Normalise -0.0 so min/max never print as "-0".
    let v = if v == 0.0 { 0.0 } else { v };
    Value::Num(format!("{v}"))
}

fn vec3_value(v: [f32; 3]) -> Value {
    Value::Arr(vec![num(v[0]), num(v[1]), num(v[2])])
}

pub fn write_glb(scene: &Scene) -> Vec<u8> {
    let lut = linear_lut();
    let vertex_count = scene.boxes.len() * 24;
    let index_count = scene.boxes.len() * 36;
    let use_u32 = vertex_count > u16::MAX as usize + 1;

    let mut positions: Vec<u8> = Vec::with_capacity(vertex_count * 12);
    let mut normals: Vec<u8> = Vec::with_capacity(vertex_count * 12);
    let mut colors: Vec<u8> = Vec::with_capacity(vertex_count * 3);
    let mut indices: Vec<u8> = Vec::with_capacity(index_count * if use_u32 { 4 } else { 2 });

    let mut pos_min = [f32::INFINITY; 3];
    let mut pos_max = [f32::NEG_INFINITY; 3];

    for (box_idx, b) in scene.boxes.iter().enumerate() {
        for (face_idx, face) in box_faces(b).iter().enumerate() {
            let color = linear_rgb(&lut, shade(b.color, face.shade_idx));
            let normal = to_gltf(face.normal);
            for corner in &face.corners {
                let p = to_gltf(*corner);
                for axis in 0..3 {
                    pos_min[axis] = pos_min[axis].min(p[axis]);
                    pos_max[axis] = pos_max[axis].max(p[axis]);
                    positions.extend_from_slice(&p[axis].to_le_bytes());
                    normals.extend_from_slice(&normal[axis].to_le_bytes());
                }
                colors.extend_from_slice(&color);
            }
            let base = (box_idx * 24 + face_idx * 4) as u32;
            for idx in [0u32, 1, 2, 0, 2, 3] {
                let v = base + idx;
                if use_u32 {
                    indices.extend_from_slice(&v.to_le_bytes());
                } else {
                    indices.extend_from_slice(&(v as u16).to_le_bytes());
                }
            }
        }
    }

    // Assemble the BIN chunk: positions, normals, colours, indices,
    // each buffer view starting on a 4-byte boundary.
    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<(usize, usize)> = Vec::new(); // (offset, length)
    for part in [&positions, &normals, &colors, &indices] {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        views.push((bin.len(), part.len()));
        bin.extend_from_slice(part);
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    let buffer_view = |i: usize, target: u64| {
        obj! {
            "buffer" => Value::u64(0),
            "byteOffset" => Value::u64(views[i].0 as u64),
            "byteLength" => Value::u64(views[i].1 as u64),
            "target" => Value::u64(target),
        }
    };

    let document = obj! {
        "asset" => obj! {
            "version" => Value::str("2.0"),
            "generator" => Value::str(concat!("dioramafit ", env!("CARGO_PKG_VERSION"))),
            "extras" => obj! {
                "seed" => Value::u64(scene.seed),
                "theme" => Value::str(scene.theme.name),
                "size" => Value::u64(u64::from(scene.size)),
                "algo_version" => Value::u64(u64::from(ALGO_VERSION)),
            },
        },
        "extensionsUsed" => Value::Arr(vec![Value::str("KHR_materials_unlit")]),
        "scene" => Value::u64(0),
        "scenes" => Value::Arr(vec![obj! {
            "name" => Value::str(format!("{}-{}", scene.theme.name, scene.seed)),
            "nodes" => Value::Arr(vec![Value::u64(0)]),
        }]),
        "nodes" => Value::Arr(vec![obj! {
            "name" => Value::str("diorama"),
            "mesh" => Value::u64(0),
        }]),
        "meshes" => Value::Arr(vec![obj! {
            "name" => Value::str("diorama"),
            "primitives" => Value::Arr(vec![obj! {
                "attributes" => obj! {
                    "POSITION" => Value::u64(0),
                    "NORMAL" => Value::u64(1),
                    "COLOR_0" => Value::u64(2),
                },
                "indices" => Value::u64(3),
                "material" => Value::u64(0),
                "mode" => Value::u64(4),
            }]),
        }]),
        "materials" => Value::Arr(vec![obj! {
            "name" => Value::str("baked-vertex-colour"),
            "pbrMetallicRoughness" => obj! {
                "baseColorFactor" => Value::Arr(vec![
                    Value::Num("1".into()), Value::Num("1".into()),
                    Value::Num("1".into()), Value::Num("1".into()),
                ]),
                "metallicFactor" => Value::Num("0".into()),
                "roughnessFactor" => Value::Num("1".into()),
            },
            "extensions" => obj! {
                "KHR_materials_unlit" => obj! {},
            },
        }]),
        "accessors" => Value::Arr(vec![
            obj! {
                "bufferView" => Value::u64(0),
                "componentType" => Value::u64(5126),
                "count" => Value::u64(vertex_count as u64),
                "type" => Value::str("VEC3"),
                "min" => vec3_value(pos_min),
                "max" => vec3_value(pos_max),
            },
            obj! {
                "bufferView" => Value::u64(1),
                "componentType" => Value::u64(5126),
                "count" => Value::u64(vertex_count as u64),
                "type" => Value::str("VEC3"),
            },
            obj! {
                "bufferView" => Value::u64(2),
                "componentType" => Value::u64(5121),
                "count" => Value::u64(vertex_count as u64),
                "type" => Value::str("VEC3"),
                "normalized" => Value::Bool(true),
            },
            obj! {
                "bufferView" => Value::u64(3),
                "componentType" => Value::u64(if use_u32 { 5125 } else { 5123 }),
                "count" => Value::u64(index_count as u64),
                "type" => Value::str("SCALAR"),
            },
        ]),
        "bufferViews" => Value::Arr(vec![
            buffer_view(0, 34962),
            buffer_view(1, 34962),
            buffer_view(2, 34962),
            buffer_view(3, 34963),
        ]),
        "buffers" => Value::Arr(vec![obj! {
            "byteLength" => Value::u64(bin.len() as u64),
        }]),
    };

    let mut json_chunk = document.to_json().into_bytes();
    while json_chunk.len() % 4 != 0 {
        json_chunk.push(b' ');
    }

    let total = 12 + 8 + json_chunk.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_chunk.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json_chunk);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    debug_assert_eq!(out.len(), total);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;
    use crate::scene::{generate, theme_by_name};

    fn read_u32(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    }

    /// Self-parse a GLB and check the structural invariants a viewer
    /// relies on: magic, chunk framing/padding, accessor bounds,
    /// POSITION min/max, index range, unit axis normals, winding.
    fn validate_glb(bytes: &[u8]) -> Value {
        assert_eq!(&bytes[0..4], b"glTF");
        assert_eq!(read_u32(bytes, 4), 2);
        assert_eq!(read_u32(bytes, 8) as usize, bytes.len());

        let json_len = read_u32(bytes, 12) as usize;
        assert_eq!(json_len % 4, 0);
        assert_eq!(&bytes[16..20], b"JSON");
        let json_text = std::str::from_utf8(&bytes[20..20 + json_len]).unwrap();
        let doc = json::parse(json_text.trim_end()).unwrap();

        let bin_header = 20 + json_len;
        let bin_len = read_u32(bytes, bin_header) as usize;
        assert_eq!(bin_len % 4, 0);
        assert_eq!(&bytes[bin_header + 4..bin_header + 8], b"BIN\0");
        assert_eq!(bin_header + 8 + bin_len, bytes.len());
        let bin = &bytes[bin_header + 8..];

        let declared = doc
            .get("buffers")
            .and_then(|b| match b {
                Value::Arr(items) => items[0].get("byteLength").and_then(Value::as_u64),
                _ => None,
            })
            .unwrap();
        assert_eq!(declared as usize, bin_len);

        let accessors = match doc.get("accessors").unwrap() {
            Value::Arr(items) => items.clone(),
            _ => panic!("accessors must be an array"),
        };
        let views = match doc.get("bufferViews").unwrap() {
            Value::Arr(items) => items.clone(),
            _ => panic!("bufferViews must be an array"),
        };
        let view_range = |accessor: &Value| -> (usize, usize) {
            let view = &views[accessor.get("bufferView").unwrap().as_u64().unwrap() as usize];
            let offset = view.get("byteOffset").unwrap().as_u64().unwrap() as usize;
            let length = view.get("byteLength").unwrap().as_u64().unwrap() as usize;
            assert_eq!(offset % 4, 0);
            assert!(offset + length <= bin.len());
            (offset, length)
        };

        let vertex_count = accessors[0].get("count").unwrap().as_u64().unwrap() as usize;
        assert_eq!(vertex_count % 24, 0);

        // POSITION: recompute min/max and compare with the accessor.
        let (off, len) = view_range(&accessors[0]);
        assert_eq!(len, vertex_count * 12);
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut positions = Vec::with_capacity(vertex_count);
        for v in 0..vertex_count {
            let mut p = [0f32; 3];
            for axis in 0..3 {
                let start = off + (v * 3 + axis) * 4;
                p[axis] = f32::from_le_bytes(bin[start..start + 4].try_into().unwrap());
                assert!(p[axis].is_finite());
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
            positions.push(p);
        }
        let parse_vec3 = |value: &Value| -> [f32; 3] {
            match value {
                Value::Arr(items) => {
                    let mut out = [0f32; 3];
                    for (i, item) in items.iter().enumerate() {
                        out[i] = match item {
                            Value::Num(raw) => raw.parse().unwrap(),
                            _ => panic!("min/max must be numbers"),
                        };
                    }
                    out
                }
                _ => panic!("min/max must be arrays"),
            }
        };
        assert_eq!(parse_vec3(accessors[0].get("min").unwrap()), min);
        assert_eq!(parse_vec3(accessors[0].get("max").unwrap()), max);

        // NORMAL: unit length, axis aligned.
        let (off, len) = view_range(&accessors[1]);
        assert_eq!(len, vertex_count * 12);
        let mut normals = Vec::with_capacity(vertex_count);
        for v in 0..vertex_count {
            let mut nrm = [0f32; 3];
            for (axis, component) in nrm.iter_mut().enumerate() {
                let start = off + (v * 3 + axis) * 4;
                *component = f32::from_le_bytes(bin[start..start + 4].try_into().unwrap());
            }
            let length = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
            assert!((length - 1.0).abs() < 1e-6, "normal not unit: {nrm:?}");
            normals.push(nrm);
        }

        // COLOR_0: normalized bytes.
        let (_, len) = view_range(&accessors[2]);
        assert_eq!(len, vertex_count * 3);
        assert_eq!(accessors[2].get("normalized"), Some(&Value::Bool(true)));

        // Indices: in range, and each triangle's geometric normal agrees
        // with its vertex normals (CCW front faces, outward).
        let index_count = accessors[3].get("count").unwrap().as_u64().unwrap() as usize;
        assert_eq!(index_count, vertex_count / 24 * 36);
        let component = accessors[3].get("componentType").unwrap().as_u64().unwrap();
        let (off, len) = view_range(&accessors[3]);
        let read_index = |k: usize| -> usize {
            match component {
                5123 => u16::from_le_bytes(bin[off + k * 2..off + k * 2 + 2].try_into().unwrap())
                    as usize,
                5125 => read_u32(bin, off + k * 4) as usize,
                other => panic!("unexpected index componentType {other}"),
            }
        };
        assert_eq!(len, index_count * if component == 5125 { 4 } else { 2 });
        for tri in 0..index_count / 3 {
            let idx = [
                read_index(tri * 3),
                read_index(tri * 3 + 1),
                read_index(tri * 3 + 2),
            ];
            for &i in &idx {
                assert!(i < vertex_count, "index {i} out of range");
            }
            let [a, b, c] = [positions[idx[0]], positions[idx[1]], positions[idx[2]]];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let nrm = normals[idx[0]];
            let dot = cross[0] * nrm[0] + cross[1] * nrm[1] + cross[2] * nrm[2];
            assert!(dot > 0.0, "triangle {tri} winding disagrees with normal");
        }
        doc
    }

    #[test]
    fn glb_structure_is_valid_for_all_themes() {
        for theme in &crate::scene::THEMES {
            let scene = generate(42, theme, 11);
            let bytes = write_glb(&scene);
            let doc = validate_glb(&bytes);
            let extras = doc.get("asset").unwrap().get("extras").unwrap().clone();
            assert_eq!(extras.get("seed").unwrap().as_u64(), Some(42));
            assert_eq!(extras.get("theme").unwrap().as_str(), Some(theme.name));
            assert_eq!(extras.get("algo_version").unwrap().as_u64(), Some(1));
            let used = doc.get("extensionsUsed").unwrap().clone();
            assert_eq!(used, Value::Arr(vec![Value::str("KHR_materials_unlit")]));
        }
    }

    #[test]
    fn glb_is_byte_deterministic() {
        let theme = theme_by_name("snow").unwrap();
        assert_eq!(
            write_glb(&generate(7, theme, 21)),
            write_glb(&generate(7, theme, 21))
        );
    }

    #[test]
    fn index_type_switches_to_u32_for_large_scenes() {
        let theme = theme_by_name("forest-day").unwrap();
        let mut scene = generate(1, theme, 7);
        // 3000 boxes => 72000 vertices, past the u16 index range.
        let filler = scene.boxes[0];
        while scene.boxes.len() < 3000 {
            scene.boxes.push(filler);
        }
        let bytes = write_glb(&scene);
        let doc = validate_glb(&bytes);
        let accessors = match doc.get("accessors").unwrap() {
            Value::Arr(items) => items.clone(),
            _ => unreachable!(),
        };
        assert_eq!(
            accessors[3].get("componentType").unwrap().as_u64(),
            Some(5125)
        );
    }

    #[test]
    fn linear_lut_endpoints_and_monotonicity() {
        let lut = linear_lut();
        assert_eq!(lut[0], 0);
        assert_eq!(lut[255], 255);
        assert!(lut.windows(2).all(|w| w[0] <= w[1]));
        // Mid grey sRGB 188 is roughly linear 0.5.
        assert!((i32::from(lut[188]) - 128).abs() <= 2);
    }
}
