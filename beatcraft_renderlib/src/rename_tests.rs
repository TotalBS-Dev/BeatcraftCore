use bs_mapping_data::easing::Easing;
use glam::{Vec2, Vec3};
use crate::mesh::*;
use crate::light_mesh::*;
use crate::named_set::Named;
use crate::shader_data::MaterialFlags;

#[derive(Clone, Copy)]
enum R {
    I(usize),
    N(&'static str),
}

fn vid(r: R) -> VertexId {
    match r {
        R::I(i) => VertexId::Index(i),
        R::N(n) => VertexId::Named(n.to_string()),
    }
}
fn uid(r: R) -> UvId {
    match r {
        R::I(i) => UvId::Index(i),
        R::N(n) => UvId::Named(n.to_string()),
    }
}
fn nid(r: R) -> NormalId {
    match r {
        R::I(i) => NormalId::Index(i),
        R::N(n) => NormalId::Named(n.to_string()),
    }
}

/// 4 indexed + named `a`, `b` of each kind, plus compute vertex `c`
/// (points: index 2 and `a`) and compute normal `cn` (index 0, index 1, `a`).
/// All data is distinct, and every id is used by some triangle corner.
fn fixture() -> Part {
    use R::*;
    let mut p = Part::default();

    p.vertices.indexed = (0..4)
        .map(|i| Vec3::new(i as f32, (i * i) as f32, 0.))
        .collect();
    p.uvs.indexed = (0..4).map(|i| Vec2::new(i as f32 + 0.5, 0.)).collect();
    p.normals.indexed = (0..4).map(|i| Vec3::new(0., i as f32 + 1., 0.)).collect();

    for (k, name) in ["a", "b"].into_iter().enumerate() {
        let k = k as f32;
        p.vertices.named.insert(Named { name: name.into(), data: Vec3::new(10. + k, 0., 1.) });
        p.uvs.named.insert(Named { name: name.into(), data: Vec2::new(20. + k, 1.) });
        p.normals.named.insert(Named { name: name.into(), data: Vec3::new(1., 30. + k, 0.) });
    }

    p.vertices.compute.insert(Named {
        name: "c".into(),
        data: ComputeVertexData {
            points: [VertexId::Index(2), VertexId::Named("a".into())],
            function: Easing::linear(),
            delta: Some(0.5),
            x: None,
            y: None,
            z: None,
        },
    });
    p.normals.compute.insert(Named {
        name: "cn".into(),
        data: ComputeNormalData {
            points: [
                VertexId::Index(0),
                VertexId::Index(1),
                VertexId::Named("a".into()),
            ],
        },
    });

    // (vertex, uv, normal) per corner
    let tris: [[(R, R, R); 3]; 3] = [
        [(I(0), I(1), I(2)), (I(2), N("a"), I(0)), (N("a"), I(3), N("a"))],
        [(I(1), I(0), N("b")), (I(3), N("b"), I(1)), (N("b"), I(2), I(3))],
        [(I(3), I(3), I(3)), (I(0), I(0), N("cn")), (N("c"), I(2), I(1))],
    ];
    p.triangles.0 = tris
        .iter()
        .map(|corners| Triangle {
            vertices: corners.map(|(v, u, n)| Vertex {
                vertex: vid(v),
                uv: uid(u),
                normal: nid(n),
                flags: MaterialFlags::new(),
            }),
            material: None,
        })
        .collect();
    p
}

#[derive(Debug, PartialEq)]
struct Snap {
    tris: Vec<Vec<(Vec3, Vec2, Vec3)>>,
    vertex_computes: Vec<Vec<Vec3>>,
    normal_computes: Vec<Vec<Vec3>>,
}

/// Plain vertex lookup (no compute vertices); used for compute points.
fn base(p: &Part, id: &VertexId) -> Vec3 {
    match id {
        VertexId::Index(i) => *p.vertices.indexed.get(*i).expect("dangling point index"),
        VertexId::Named(n) => *p.vertices.named.get(n).expect("dangling point name"),
    }
}

fn snapshot(p: &Part) -> Snap {
    let tris = p
        .triangles
        .0
        .iter()
        .map(|t| {
            t.vertices
                .iter()
                .map(|c| {
                    let v = p.resolve_vertex(&c.vertex).expect("dangling vertex");
                    let u = match &c.uv {
                        UvId::Index(i) => *p.uvs.indexed.get(*i).expect("dangling uv index"),
                        UvId::Named(n) => *p.uvs.named.get(n).expect("dangling uv name"),
                    };
                    let nm = match &c.normal {
                        NormalId::Index(i) => {
                            *p.normals.indexed.get(*i).expect("dangling normal index")
                        }
                        NormalId::Named(n) => match p.normals.named.get(n) {
                            Some(v) => *v,
                            None => p
                                .normals
                                .compute
                                .get(n)
                                .expect("dangling normal name")
                                .compute(p)
                                .expect("normal compute"),
                        },
                    };
                    (v, u, nm)
                })
                .collect()
        })
        .collect();

    Snap {
        tris,
        vertex_computes: p
            .vertices
            .compute
            .iter()
            .map(|c| c.data.points.iter().map(|id| base(p, id)).collect())
            .collect(),
        normal_computes: p
            .normals
            .compute
            .iter()
            .map(|c| c.data.points.iter().map(|id| base(p, id)).collect())
            .collect(),
    }
}

macro_rules! rename_tests {
        ($mod_name:ident, $field:ident, $rename:ident, $Ref:ident) => {
            mod $mod_name {
                use super::*;

                #[test]
                fn index_to_index_moves_data_and_keeps_references() {
                    for i in 0..4 {
                        for j in 0..4 {
                            let mut p = fixture();
                            let before = snapshot(&p);
                            let mut expected = p.$field.indexed.clone();
                            let moved = expected.remove(i);
                            expected.insert(j, moved);

                            p.$rename(Rename { from: $Ref::Index(i), to: $Ref::Index(j) })
                                .unwrap();

                            assert_eq!(p.$field.indexed, expected, "data order, {i} -> {j}");
                            assert_eq!(snapshot(&p), before, "references, {i} -> {j}");
                        }
                    }
                }

                #[test]
                fn index_to_named() {
                    for i in 0..4 {
                        let mut p = fixture();
                        let before = snapshot(&p);
                        let moved = p.$field.indexed[i].clone();

                        p.$rename(Rename { from: $Ref::Index(i), to: $Ref::Named("new") })
                            .unwrap();

                        assert_eq!(p.$field.indexed.len(), 3);
                        assert_eq!(p.$field.named.get("new"), Some(&moved));
                        assert_eq!(snapshot(&p), before, "index {i}");
                    }
                }

                #[test]
                fn named_to_index() {
                    for j in 0..=4 {
                        let mut p = fixture();
                        let before = snapshot(&p);
                        let moved = p.$field.named.get("a").unwrap().clone();

                        p.$rename(Rename { from: $Ref::Named("a"), to: $Ref::Index(j) })
                            .unwrap();

                        assert!(!p.$field.named.contains("a"));
                        assert_eq!(p.$field.indexed.len(), 5);
                        assert_eq!(p.$field.indexed[j], moved);
                        assert_eq!(snapshot(&p), before, "insert at {j}");
                    }
                }

                #[test]
                fn named_to_named() {
                    let mut p = fixture();
                    let before = snapshot(&p);
                    p.$rename(Rename { from: $Ref::Named("a"), to: $Ref::Named("z") })
                        .unwrap();
                    assert!(!p.$field.named.contains("a"));
                    assert!(p.$field.named.contains("z"));
                    assert_eq!(snapshot(&p), before);
                }

                #[test]
                fn name_collision_changes_nothing() {
                    let mut p = fixture();
                    let before = snapshot(&p);
                    let res = p.$rename(Rename { from: $Ref::Named("a"), to: $Ref::Named("b") });
                    assert!(res.is_err());
                    assert!(p.$field.named.contains("a") && p.$field.named.contains("b"));
                    assert_eq!(snapshot(&p), before);
                }

                #[test]
                fn same_id_is_a_noop() {
                    let mut p = fixture();
                    let before = snapshot(&p);
                    p.$rename(Rename { from: $Ref::Index(1), to: $Ref::Index(1) }).unwrap();
                    p.$rename(Rename { from: $Ref::Named("a"), to: $Ref::Named("a") }).unwrap();
                    assert_eq!(snapshot(&p), before);
                }
            }
        };
    }

rename_tests!(vertex, vertices, rename_vertex, VertexIdRef);
rename_tests!(uv, uvs, rename_uv, UvIdRef);
rename_tests!(normal, normals, rename_normal, NormalIdRef);

// ---- compute entries ----

#[test]
fn vertex_rename_cannot_take_a_compute_name() {
    let mut p = fixture();
    let before = snapshot(&p);
    let res = p.rename_vertex(Rename {
        from: VertexIdRef::Named("a"),
        to: VertexIdRef::Named("c"),
    });
    assert!(res.is_err());
    assert_eq!(snapshot(&p), before);
}

#[test]
fn normal_rename_cannot_take_a_compute_name() {
    let mut p = fixture();
    let before = snapshot(&p);
    let res = p.rename_normal(Rename {
        from: NormalIdRef::Named("a"),
        to: NormalIdRef::Named("cn"),
    });
    assert!(res.is_err());
    assert_eq!(snapshot(&p), before);
}

#[test]
fn rename_compute_vertex() {
    let mut p = fixture();
    let before = snapshot(&p);
    p.rename_vertex(Rename {
        from: VertexIdRef::Named("c"),
        to: VertexIdRef::Named("d"),
    })
        .unwrap();
    assert!(p.vertices.compute.contains("d") && !p.vertices.compute.contains("c"));
    assert_eq!(snapshot(&p), before);
}

#[test]
fn compute_vertex_to_index_bakes_its_value() {
    for j in 0..=4 {
        let mut p = fixture();
        let before = snapshot(&p);
        let value = p.resolve_vertex(VertexIdRef::Named("c")).unwrap();

        p.rename_vertex(Rename {
            from: VertexIdRef::Named("c"),
            to: VertexIdRef::Index(j),
        })
            .unwrap();

        assert!(!p.vertices.compute.contains("c"));
        assert_eq!(p.vertices.indexed[j], value);
        let after = snapshot(&p);
        assert_eq!(after.tris, before.tris, "insert at {j}");
        assert_eq!(after.normal_computes, before.normal_computes, "insert at {j}");
    }
}

#[test]
fn compute_normal_to_index_bakes_its_value() {
    for j in 0..=4 {
        let mut p = fixture();
        let before = snapshot(&p);

        p.rename_normal(Rename {
            from: NormalIdRef::Named("cn"),
            to: NormalIdRef::Index(j),
        })
            .unwrap();

        assert!(!p.normals.compute.contains("cn"));
        let after = snapshot(&p);
        assert_eq!(after.tris, before.tris, "insert at {j}");
        assert_eq!(after.vertex_computes, before.vertex_computes, "insert at {j}");
    }
}