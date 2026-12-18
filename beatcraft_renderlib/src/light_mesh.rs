use std::cmp::{Ordering, Reverse};
use std::fs;
use std::hash::Hash;
use std::mem::swap;
use std::path::Path;
use ahash::{HashMap, HashSet};
use glam::{BVec3A, FloatExt, Mat4, Quat, Vec2, Vec3, Vec3A};
use hashbrown::hash_table::Entry;
use indexmap::IndexMap;
use crate::byte_hash_map::{ByteHash, ByteHashMap};
use crate::mesh::{BillboardData, BloomfogStyle, ComputeNormalData, ComputeVertexData, LightMeshData, MaterialData, MeshType, NormalId, NormalIdRef, PartData, PlacementData, ShaderSettingsData, StateSet, TriangleData, TriangleEntry, UvId, UvIdRef, VertRefData, VertexId, VertexIdRef};
use crate::named_set::{Named, NamedSet, RenameError};
use crate::shader_data::MaterialFlags;

#[derive(thiserror::Error, Debug)]
pub enum ResolveError {
    #[error("Invalid index {0} for Vertices of length {1}")]
    InvalidIndex(usize, usize),
    #[error("Invalid vertex name '{0}'")]
    InvalidName(String),
}

#[derive(thiserror::Error, Debug)]
pub enum LightMeshLoadError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error(transparent)]
    SerdeError(#[from] serde_json::Error),
}


#[derive(Clone, Debug, Default)]
pub struct Vertices {
    pub indexed: Vec<Vec3>,
    pub named: NamedSet<Vec3>,
    pub compute: NamedSet<ComputeVertexData>,
}

#[derive(Clone, Debug, Default)]
pub struct UVs {
    pub indexed: Vec<Vec2>,
    pub named: NamedSet<Vec2>,
}

#[derive(Clone, Debug, Default)]
pub struct Normals {
    pub indexed: Vec<Vec3>,
    pub named: NamedSet<Vec3>,
    pub compute: NamedSet<ComputeNormalData>,
}

#[derive(Clone, Debug)]
pub struct Vertex {
    pub vertex: VertexId,
    pub uv: UvId,
    pub normal: NormalId,
    pub flags: MaterialFlags,
}

#[derive(Clone, Debug)]
pub struct Triangle {
    pub vertices: [Vertex; 3],
    pub material: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Triangles(pub Vec<Triangle>);

#[derive(Clone, Debug, Default)]
pub struct Part {
    pub vertices: Vertices,
    pub uvs: UVs,
    pub normals: Normals,
    pub triangles: Triangles,
}

#[derive(Clone, Debug)]
pub struct TextureEntry {
    pub index: u8,
    pub identifier: String,
}

#[derive(Clone, Debug)]
pub struct PlacementDataRemap {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug)]
pub struct Placement {
    pub part: String,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    pub billboard: Option<BillboardData>,
    pub shader_settings: Option<ShaderSettingsData>,
    pub remap_data: Vec<PlacementDataRemap>,
}

#[derive(Clone, Debug, Default)]
pub struct LightMesh {
    pub mesh_type: MeshType,
    pub credits: Vec<String>,
    pub parts: NamedSet<Part>,
    pub placements: Vec<Placement>,
    pub textures: Vec<TextureEntry>,
    pub data: NamedSet<MaterialData>,
    pub cull: bool,
    pub do_bloom: bool,
    pub do_mirroring: bool,
    pub bloomfog_style: BloomfogStyle,
    pub do_solid: bool,
}

#[cfg(feature = "renaming")]
#[derive(Copy, Clone, Debug)]
pub struct Rename<T> {
    pub from: T,
    pub to: T,
}


impl From<Vec<TriangleEntry>> for Triangles {
    fn from(value: Vec<TriangleEntry>) -> Self {
        let mut defaults = (UvId::Index(0), NormalId::Index(0));
        let mut tris = Vec::new();

        for tri in value {
            match tri {
                TriangleEntry::StateSet(StateSet { uv, normal }) => {
                    if let Some(uv) = uv {
                        defaults.0 = uv;
                    }
                    if let Some(normal) = normal {
                        defaults.1 = normal;
                    }
                }
                TriangleEntry::Triangle(
                    TriangleData {
                        verts: [a, b, c],
                        mat,
                    }
                ) => tris.push(Triangle {
                    vertices: [
                        a.resolve(&defaults),
                        b.resolve(&defaults),
                        c.resolve(&defaults),
                    ],
                    material: mat,
                })
            }
        }

        Self(tris)
    }
}

impl From<Triangles> for Vec<TriangleEntry> {
    fn from(value: Triangles) -> Self {
        #[cfg(feature = "tracing")]
        let span = tracing::debug_span!("mesh-optimizer");
        #[cfg(feature = "tracing")]
        let _guard = span.enter();
        let mut sections = IndexMap::new();

        #[cfg(feature = "tracing")]
        tracing::debug!(?value, "Starting with {} triangles", value.0.len());
        // Data size optimization loop
        for Triangle {
            vertices:
            [
            Vertex {
                vertex: v0,
                uv: u0,
                normal: n0,
                flags: f0,
            },
            Vertex {
                vertex: v1,
                uv: u1,
                normal: n1,
                flags: f1,
            },
            Vertex {
                vertex: v2,
                uv: u2,
                normal: n2,
                flags: f2,
            },
            ],
            material,
        } in value.0
        {
            let f0 = if f0.is_empty() {
                None
            } else {
                Some(f0)
            };
            let f1 = if f1.is_empty() {
                None
            } else {
                Some(f1)
            };
            let f2 = if f2.is_empty() {
                None
            } else {
                Some(f2)
            };
            let matching_normals = n0 == n1 && n1 == n2;
            let matching_uvs = u0 == u1 && u1 == u2;
            if matching_uvs && matching_normals {
                let key = (u0.clone(), n0.clone());
                if !sections.contains_key(&key) {
                    sections.insert(key.clone(), Vec::new());
                }
                let list = unsafe { sections.get_mut(&key).unwrap_unchecked() };

                list.push(TriangleData {
                    verts: [
                        VertRefData::Bare(v0, f0),
                        VertRefData::Bare(v1, f1),
                        VertRefData::Bare(v2, f2),
                    ],
                    mat: material,
                });
            } else if !matching_uvs && matching_normals {
                let common = if u1 == u2 { &u1 } else { &u0 };

                let key = (common.clone(), n0.clone());
                if !sections.contains_key(&key) {
                    sections.insert(key.clone(), Vec::new());
                }
                let list = unsafe { sections.get_mut(&key).unwrap_unchecked() };

                let v2 = if u2 == *common {
                    VertRefData::Bare(v2, f2)
                } else {
                    VertRefData::WithUv(v2, u2, f2)
                };
                let v0_m = u0 == *common;
                let v1 = if u1 == *common {
                    VertRefData::Bare(v1, f1)
                } else {
                    VertRefData::WithUv(v1, u1, f1)
                };
                let v0 = if v0_m {
                    VertRefData::Bare(v0, f0)
                } else {
                    VertRefData::WithUv(v0, u0, f0)
                };

                list.push(TriangleData {
                    verts: [v0, v1, v2],
                    mat: material,
                });
            } else {
                let uc = if u1 == u2 { &u1 } else { &u0 };
                let nc = if n1 == n2 { &n1 } else { &n0 };

                let key = (uc.clone(), nc.clone());
                if !sections.contains_key(&key) {
                    sections.insert(key.clone(), Vec::new());
                }
                let list = unsafe { sections.get_mut(&key).unwrap_unchecked() };

                let v2 = if u2 == *uc {
                    if n2 == *nc {
                        VertRefData::Bare(v2, f2)
                    } else {
                        VertRefData::Full(v2, u2, n2, f2)
                    }
                } else if n2 == *nc {
                    VertRefData::WithUv(v2, u2, f2)
                } else {
                    VertRefData::Full(v2, u2, n2, f2)
                };
                let v0_u = u0 == *uc;
                let v0_n = n0 == *nc;
                let v1 = if u1 == *uc {
                    if n1 == *nc {
                        VertRefData::Bare(v1, f1)
                    } else {
                        VertRefData::Full(v1, u1, n1, f1)
                    }
                } else if n1 == *nc {
                    VertRefData::WithUv(v1, u1, f1)
                } else {
                    VertRefData::Full(v1, u1, n1, f1)
                };
                let v0 = if v0_u {
                    if v0_n {
                        VertRefData::Bare(v0, f0)
                    } else {
                        VertRefData::Full(v0, u0, n0, f0)
                    }
                } else if v0_n {
                    VertRefData::WithUv(v0, u0, f0)
                } else {
                    VertRefData::Full(v0, u0, n0, f0)
                };
                list.push(TriangleData {
                    verts: [v0, v1, v2],
                    mat: material,
                });
            }
        }

        #[cfg(feature = "tracing")]
        tracing::debug!(?sections, "Optimized to {} sections", sections.len());

        // Final data packing
        let mut entries = Vec::new();
        let mut current = (UvId::Index(0), NormalId::Index(0));

        for (section, tris) in sections {
            let uv = if section.0 == current.0 {
                None
            } else {
                current.0 = section.0.clone();
                Some(section.0)
            };
            let normal = if section.1 == current.1 {
                None
            } else {
                current.1 = section.1.clone();
                Some(section.1)
            };

            let set = StateSet { uv, normal };

            entries.push(TriangleEntry::StateSet(set));

            for tri in tris {
                entries.push(TriangleEntry::Triangle(tri));
            }
        }
        #[cfg(feature = "tracing")]
        tracing::debug!(?entries, "Packed to {} entries", entries.len());
        entries
    }
}

impl From<PartData> for Part {
    fn from(value: PartData) -> Self {
        Self {
            vertices: Vertices {
                indexed: value.vertices,
                named: value.named_vertices
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                compute: value.compute_vertices
                    .into_iter()
                    .map(Into::into)
                    .collect(),
            },
            uvs: UVs {
                indexed: value.uvs,
                named: value.named_uvs
                    .into_iter()
                    .map(Into::into)
                    .collect(),
            },
            normals: Normals {
                indexed: value.normals,
                named: value.named_normals
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                compute: value.compute_normals
                    .into_iter()
                    .map(Into::into)
                    .collect(),
            },
            triangles: value.triangles.into(),
        }
    }
}

impl From<Part> for PartData {
    fn from(value: Part) -> Self {
        let Vertices {
            indexed: vertices,
            named: nv,
            compute: cv,
        } = value.vertices;
        let UVs {
            indexed: uvs,
            named: nu,
        } = value.uvs;
        let Normals {
            indexed: normals,
            named: nn,
            compute: cn,
        } = value.normals;

        Self {
            vertices,
            named_vertices: nv.into_iter().map(Into::into).collect(),
            compute_vertices: cv.into_iter().map(Into::into).collect(),
            uvs,
            named_uvs: nu.into_iter().map(Into::into).collect(),
            normals,
            named_normals: nn.into_iter().map(Into::into).collect(),
            compute_normals: cn.into_iter().map(Into::into).collect(),
            triangles: vec![],
        }
    }
}

impl From<(String, String)> for PlacementDataRemap {
    fn from(value: (String, String)) -> Self {
        Self {
            from: value.0,
            to: value.1,
        }
    }
}

impl From<PlacementDataRemap> for (String, String) {
    fn from(value: PlacementDataRemap) -> Self {
        (value.from, value.to)
    }
}

impl From<(u8, String)> for TextureEntry {
    fn from(value: (u8, String)) -> Self {
        Self {
            index: value.0,
            identifier: value.1,
        }
    }
}

impl From<TextureEntry> for (u8, String) {
    fn from(value: TextureEntry) -> Self {
        (value.index, value.identifier)
    }
}

impl From<PlacementData> for Placement {
    fn from(value: PlacementData) -> Self {
        Self {
            part: value.part,
            position: value.position,
            rotation: value.rotation,
            scale: value.scale,
            billboard: value.billboard,
            shader_settings: value.shader_settings,
            remap_data: value.remap_data
                .into_iter()
                .map(Into::into)
                .collect(),
        }
    }
}

impl From<Placement> for PlacementData {
    fn from(value: Placement) -> Self {
        Self {
            part: value.part,
            position: value.position,
            rotation: value.rotation,
            scale: value.scale,
            billboard: value.billboard,
            shader_settings: value.shader_settings,
            remap_data: value.remap_data
                .into_iter()
                .map(Into::into)
                .collect(),
        }
    }
}

impl From<LightMeshData> for LightMesh {
    fn from(value: LightMeshData) -> Self {
        Self {
            mesh_type: value.mesh_type,
            credits: value.credits,
            parts: value.parts
                .into_iter()
                .collect(),
            placements: value.mesh
                .into_iter()
                .map(Into::into)
                .collect(),
            textures: value.textures
                .into_iter()
                .map(Into::into)
                .collect(),
            data: value.data
                .into_iter()
                .map(Into::into)
                .collect(),
            cull: value.cull,
            do_bloom: value.bloom_pass,
            do_mirroring: value.mirror_pass,
            bloomfog_style: value.bloomfog_style,
            do_solid: value.solid_pass,
        }
    }
}

impl From<LightMesh> for LightMeshData {
    fn from(value: LightMesh) -> Self {
        Self {
            mesh_format: Default::default(),
            mesh_type: value.mesh_type,
            credits: value.credits,
            parts: value.parts
                .into_iter()
                .map(Into::into)
                .collect(),
            mesh: value.placements
                .into_iter()
                .map(Into::into)
                .collect(),
            textures: value.textures
                .into_iter()
                .map(Into::into)
                .collect(),
            data: value.data
                .into_iter()
                .map(Into::into)
                .collect(),
            cull: value.cull,
            bloom_pass: value.do_bloom,
            mirror_pass: value.do_mirroring,
            solid_pass: value.do_solid,
            bloomfog_style: value.bloomfog_style,
        }
    }
}


impl LightMesh {

    fn get_data(&self, id: &str) -> Option<&MaterialData> {
        self.data.iter().find_map(|d| {
            (d.name == id).then(|| &d.data)
        })
    }

    pub fn load(path: &Path) -> Result<Self, LightMeshLoadError> {
        let raw = fs::read_to_string(path)?;
        let raw: LightMeshData = serde_json::from_str(&raw)?;
        Ok(raw.into())
    }

    pub fn resolve_data(&self, id: Option<impl AsRef<str>>) -> Option<&MaterialData> {
        let id = id.as_ref().map(AsRef::as_ref);
        self.get_data(id.unwrap_or("default"))
    }
    
    pub fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys()
    }
}

#[cfg(feature = "renaming")]
impl<T> Rename<T> {
    pub fn new(from: T, to: T) -> Self {
        Self {
            from,
            to,
        }
    }
}

#[cfg(feature = "renaming")]
impl LightMesh {
    pub fn rename_data(&mut self, swap: Rename<&str>) -> Result<(), RenameError> {
        self.data.rename(swap)
    }

    pub fn rename_part(&mut self, swap: Rename<&str>) -> Result<(), RenameError> {
        self.parts.rename(swap)?;
        for placement in self.placements.iter_mut() {
            if placement.part == swap.from {
                placement.part = swap.to.to_string();
            }
        }
        Ok(())
    }

}


impl ComputeVertexData {
    pub fn compute(&self, part: &Part) -> Result<Vec3, ResolveError> {
        #[cfg(feature = "tracing")]
        let span = tracing::debug_span!("compute-vertex");
        #[cfg(feature = "tracing")]
        let _guard = span.enter();

        fn write_opt_f(f: Option<f32>) -> std::borrow::Cow<'static, str> {
            match f {
                Some(f) => f.to_string().into(),
                None => "--".into(),
            }
        }


        tracing::debug!(start=?self.points[0], end=?self.points[1], "Interpolating");
        let a: Vec3A = part.resolve_vertex(&self.points[0])?.into();
        let b: Vec3A = part.resolve_vertex(&self.points[1])?.into();
        tracing::debug!(start=?a, end=?b, "Resolved vertices");
        let dt0 = self.delta.unwrap_or_default();
        let dt = self.function.apply(dt0);
        let mut c = a.lerp(b, dt);
        tracing::debug!(
            raw_dt=dt0, dt, point=?c,
            "Interpolating by xyz: [{}, {}, {}]",
            write_opt_f(self.x),
            write_opt_f(self.y),
            write_opt_f(self.z),
        );

        let delta = b - a;
        let v = Vec3A::select(delta.cmpeq(Vec3A::ZERO), Vec3A::ZERO, delta.signum());

        let driver = self.z
            .map(|z| (z, delta.z, v.z))
            .or_else(|| self.y.map(|y| (y, delta.y, v.y)))
            .or_else(|| self.x.map(|x| (x, delta.x, v.x)));

        if let Some((offset, d, s)) = driver {
            let t = f32::inverse_lerp(0., d, s * offset);

            let mask = BVec3A::new(self.x.is_some(), self.y.is_some(), self.z.is_some());
            let offsets = Vec3A::new(
                self.x.unwrap_or(0.),
                self.y.unwrap_or(0.),
                self.z.unwrap_or(0.),
            );

            let exact = a + offsets * v;
            let along = a + delta * t;
            c = Vec3A::select(mask, exact, along);
        }

        Ok(c.into())
    }
}

impl ComputeNormalData {
    pub fn compute(&self, part: &Part) -> Result<Vec3, ResolveError> {
        let a = part.resolve_vertex(&self.points[0])?;
        let b = part.resolve_vertex(&self.points[1])?;
        let c = part.resolve_vertex(&self.points[2])?;

        let ab = b - a;
        let ac = c - a;

        Ok(ab.cross(ac).normalize())
    }
}

pub trait ContainsId {
    fn contained(self, part: &Part) -> bool;
}

impl ContainsId for VertexId {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_vertex(&self)
    }
}

impl ContainsId for &VertexId {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_vertex(self)
    }
}

impl<'s> ContainsId for VertexIdRef<'s> {
    fn contained(self, part: &Part) -> bool {
        part.contains_vertex(self)
    }
}

impl ContainsId for UvId {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_uv(&self)
    }
}

impl ContainsId for &UvId {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_uv(self)
    }
}

impl<'s> ContainsId for UvIdRef<'s> {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_uv(self)
    }
}

impl ContainsId for NormalId {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_normal(&self)
    }
}

impl ContainsId for &NormalId {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_normal(self)
    }
}

impl<'s> ContainsId for NormalIdRef<'s> {
    #[inline]
    fn contained(self, part: &Part) -> bool {
        part.contains_normal(self)
    }
}

impl Part {
    pub fn resolve_vertex<'s>(&self, id: impl Into<VertexIdRef<'s>>) -> Result<Vec3, ResolveError> {
        match id.into() {
            VertexIdRef::Index(i) => self.vertices.indexed
                .get(i)
                .copied()
                .ok_or_else(|| ResolveError::InvalidIndex(i, self.vertices.indexed.len())),
            VertexIdRef::Named(n) => {
                if let Some(v) = self.vertices.named.get(n) {
                    Ok(*v)
                } else {
                    self.vertices
                        .compute
                        .get(n)
                        .ok_or_else(|| ResolveError::InvalidName(n.to_string()))?
                        .compute(self)
                }
            }
        }
    }

    /// if the id is invalid, Vec2::ZERO is returned.
    pub fn resolve_uv<'s>(&self, id: impl Into<UvIdRef<'s>>) -> Vec2 {
        match id.into() {
            UvIdRef::Index(i) => self.uvs.indexed
                .get(i)
                .copied()
                .unwrap_or_default(),
            UvIdRef::Named(n) => self.uvs.named
                .get(n)
                .copied()
                .unwrap_or_default()
        }
    }

    pub fn resolve_uv_mut<'s>(&mut self, id: impl Into<UvIdRef<'s>>) -> Option<&mut Vec2> {
        match id.into() {
            UvIdRef::Index(i) => self.uvs.indexed.get_mut(i),
            UvIdRef::Named(n) => self.uvs.named.get_mut(n),
        }
    }

    /// if the normal is invalid, Vec3::Y is returned.
    /// A compute vertex may return an error if it references a vertex
    /// that does not exist.
    pub fn resolve_normal<'s>(&self, id: impl Into<NormalIdRef<'s>>) -> Result<Vec3, ResolveError> {
        match id.into() {
            NormalIdRef::Index(i) => Ok(self.normals.indexed
                .get(i)
                .copied()
                .unwrap_or(Vec3::Y)),
            NormalIdRef::Named(n) => {
                if let Some(v) = self.normals.named.get(n) {
                    Ok(*v)
                } else if let Some(v) = self.normals.compute.get(n) {
                    v.compute(self)
                } else {
                    Ok(Vec3::Y)
                }
            }
        }
    }

    pub fn contains_vertex<'s>(&self, id: impl Into<VertexIdRef<'s>>) -> bool {
        match id.into() {
            VertexIdRef::Index(i) => i < self.vertices.indexed.len(),
            VertexIdRef::Named(n) => {
                self.vertices.named.contains(n) || self.vertices.compute.contains(n)
            }
        }
    }

    pub fn contains_uv<'s>(&self, id: impl Into<UvIdRef<'s>>) -> bool {
        match id.into() {
            UvIdRef::Index(i) => i < self.uvs.indexed.len(),
            UvIdRef::Named(n) => self.uvs.named.contains(n),
        }
    }

    pub fn contains_normal<'s>(&self, id: impl Into<NormalIdRef<'s>>) -> bool {
        match id.into() {
            NormalIdRef::Index(i) => i < self.normals.indexed.len(),
            NormalIdRef::Named(n) => {
                self.normals.named.contains(n) || self.normals.compute.contains(n)
            }
        }
    }

    pub fn contains<C: ContainsId>(&self, id: C) -> bool {
        id.contained(self)
    }

    pub fn dedupe_data(&mut self) {
        #[cfg(feature = "tracing")]
        let span = tracing::debug_span!("dedupe-mesh-data");
        #[cfg(feature = "tracing")]
        let _guard = span.enter();

        let mut v_i = dedupe_vec(&self.vertices.indexed);
        let mut v_n = dedupe_set(&self.vertices.named);
        let mut v_c = dedupe_set(&self.vertices.compute);

        let mut u_i = dedupe_vec(&self.uvs.indexed);
        let mut u_n = dedupe_set(&self.uvs.named);

        let mut n_i = dedupe_vec(&self.normals.indexed);
        let mut n_n = dedupe_set(&self.normals.named);
        let mut n_c = dedupe_set(&self.normals.compute);

        for tri in self.triangles.0.iter_mut() {
            tri.remap(
                &v_i.backmap,
                &v_n.backmap,
                &v_c.backmap,
                &u_i.backmap,
                &u_n.backmap,
                &n_i.backmap,
                &n_n.backmap,
                &n_c.backmap,
            )
        }

        swap(&mut self.vertices.indexed, &mut v_i.updated);
        swap(&mut self.vertices.named, &mut v_n.updated);
        swap(&mut self.vertices.compute, &mut v_c.updated);

        swap(&mut self.uvs.indexed, &mut u_i.updated);
        swap(&mut self.uvs.named, &mut u_n.updated);

        swap(&mut self.normals.indexed, &mut n_i.updated);
        swap(&mut self.normals.named, &mut n_n.updated);
        swap(&mut self.normals.compute, &mut n_c.updated);

    }

    /// Filters to only the triangles with all vertices specified in ids.
    pub fn filter_triangles_reductive<'s, V, I>(
        &'s self,
        ids: V,
    ) -> impl Iterator<Item = &'s Triangle> + 's
    where
        V: AsRef<[I]> + 's,
        I: PartialEq<VertexId>,
    {
        self.triangles.0
            .iter()
            .filter(move |t| {
                t.vertices.iter().all(|v| {
                    ids.as_ref().iter().any(|i| i.eq(&v.vertex))
                })
            })
    }

    /// Filters to only the triangles with all vertices specified in ids.
    pub fn filter_triangles_reductive_mut<'s, V, I>(
        &'s mut self,
        ids: V,
    ) -> impl Iterator<Item = &'s mut Triangle> + 's
    where
        V: AsRef<[I]> + 's,
        I: PartialEq<VertexId>,
    {
        self.triangles.0
            .iter_mut()
            .filter(move |t| {
                t.vertices.iter().all(|v| {
                    ids.as_ref().iter().any(|i| i.eq(&v.vertex))
                })
            })
    }

    /// Filters the input ids to only contain ids that form a triangle with
    /// ids found in the input ids.
    pub fn filter_triangle_vertices<'s, I>(
        &mut self,
        ids: &'s [I],
    ) -> impl Iterator<Item = &'s I> + 's
    where
        I: PartialEq<VertexId> + Eq + Hash + 's,
    {
        // Collect into set first to remove duplicate values.
        let set: HashSet<_> = self.filter_triangles_reductive(ids)
            .flat_map(move |t| {
                t.vertices
                    .iter()
                    .filter_map(move |v| {
                        ids.iter()
                            .find(|i| (*i).eq(&v.vertex))
                    })
            })
            .collect();
        set.into_iter()
    }

    pub fn filter_non_compute_vertices<'s, I>(
        &'s mut self,
        ids: &'s [I],
    ) -> impl Iterator<Item = &'s mut Vec3> + 's
    where
        I: PartialEq<VertexIdRef<'s>>
    {
        self.vertices.indexed
            .iter_mut()
            .enumerate()
            .filter_map(|(i, v)| {
                ids.iter()
                    .any(|id| id.eq(&VertexIdRef::Index(i)))
                    .then_some(v)
            })
            .chain(
                self.vertices.named
                    .iter_mut()
                    .filter_map(|(n, v)| {
                        ids.iter()
                            .any(|id| id.eq(&VertexIdRef::Named(n)))
                            .then_some(v)
                    })
            )
    }

    pub fn get_valid_vertex_ids(&self) -> impl Iterator<Item = VertexIdRef<'_>> + '_ {
        (0..self.vertices.indexed.len())
            .map(VertexIdRef::Index)
            .chain(
                self.vertices
                    .named
                    .keys()
                    .map(VertexIdRef::Named)
            )
            .chain(
                self.vertices
                    .compute
                    .keys()
                    .map(VertexIdRef::Named)
            )
    }

    pub fn get_valid_uv_ids(&self) -> impl Iterator<Item = UvIdRef<'_>> + '_ {
        (0..self.uvs.indexed.len())
            .map(UvIdRef::Index)
            .chain(
                self.uvs
                    .named
                    .keys()
                    .map(UvIdRef::Named)
            )
    }

    pub fn get_valid_normal_ids(&self) -> impl Iterator<Item = NormalIdRef<'_>> + '_ {
        (0..self.normals.indexed.len())
            .map(NormalIdRef::Index)
            .chain(
                self.normals
                    .named
                    .keys()
                    .map(NormalIdRef::Named)
            )
            .chain(
                self.normals
                    .compute
                    .keys()
                    .map(NormalIdRef::Named)
            )
    }

    pub fn delete_triangles_with_all_vertices<V, I>(&mut self, vertices: V)
    where
        V: AsRef<[I]>,
        I: PartialEq<VertexId>,
    {
        let ids = vertices.as_ref();
        self.triangles.0
            .retain(|tri| {
                !tri.vertices
                    .iter()
                    .all(|v| {
                        ids.iter().any(|v2| v2.eq(&v.vertex))
                    })
            })
    }

    /// Treats the selection as a triangle strip: every consecutive triple of
    /// vertices is a triangle the user is asking for, wound to face `eye`.
    ///
    /// - If all of those (front-facing) triangles already exist, exactly those
    ///   are deleted.
    /// - Otherwise the missing ones are created.
    ///
    /// A triangle on the same vertices with the opposite winding doesn't count
    /// as existing, so patching a hole you can only see the back of adds a new
    /// triangle instead of deleting the invisible one. Triangles that merely
    /// have all three vertices selected are never touched.
    pub fn toggle_triangles(&mut self, vertices: &[VertexId], eye: Vec3) {
        // Camera-facing triples, one per distinct vertex set.
        let mut wanted: Vec<[VertexId; 3]> = Vec::new();
        for w in vertices.windows(3) {
            let [a, b, c] = w else { unreachable!() };
            if a == b || b == c || a == c {
                continue;
            }
            let (Ok(va), Ok(vb), Ok(vc)) = (
                self.resolve_vertex(a),
                self.resolve_vertex(b),
                self.resolve_vertex(c),
            ) else {
                continue;
            };
            let (mut a, mut c) = (a.clone(), c.clone());
            if (vb - va).cross(vc - va).dot(va - eye) > 0. {
                swap(&mut a, &mut c);
            }
            let tri = [a, b.clone(), c];
            if !wanted.iter().any(|x| same_set(x, &tri)) {
                wanted.push(tri);
            }
        }
        if wanted.is_empty() {
            return;
        }

        let missing: Vec<&[VertexId; 3]> = wanted
            .iter()
            .filter(|w| !self.triangles.0.iter().any(|t| same_winding(w, t)))
            .collect();

        if missing.is_empty() {
            self.triangles
                .0
                .retain(|t| !wanted.iter().any(|w| same_winding(w, t)));
            return;
        }

        for ids in missing {
            let [a, b, c] = ids.clone().map(|vertex| Vertex {
                vertex,
                uv: UvId::Index(0),
                normal: NormalId::Index(0),
                flags: MaterialFlags::new(),
            });
            self.triangles.0.push(Triangle {
                vertices: [a, b, c],
                material: None,
            });
        }
    }

    pub fn flip_triangles<V, I>(&mut self, vertices: V)
    where
        V: AsRef<[I]>,
        I: PartialEq<VertexId>,
    {
        for tri in self.filter_triangles_reductive_mut(vertices) {
            tri.flip_winding();
        }
    }

}

/// Same three ids in any order. Both triples must have distinct ids.
fn same_set(a: &[VertexId; 3], b: &[VertexId; 3]) -> bool {
    a.iter().all(|id| b.contains(id))
}

/// Same three ids in the same cyclic order, so [a,b,c] == [b,c,a]
/// but not [a,c,b].
fn same_winding(w: &[VertexId; 3], t: &Triangle) -> bool {
    let ids = [
        &t.vertices[0].vertex,
        &t.vertices[1].vertex,
        &t.vertices[2].vertex,
    ];
    (0..3).any(|k| (0..3).all(|i| *ids[(i + k) % 3] == w[i]))
}

#[cfg(feature = "renaming")]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct CascadeDeltas {
    pub vertex: i64,
    pub uv: i64,
    pub normal: i64,
}

#[cfg(feature = "renaming")]
impl CascadeDeltas {
    fn negative(&self) -> bool {
        self.vertex < 0 || self.uv < 0 || self.normal < 0
    }
}

#[cfg(feature = "renaming")]
#[derive(thiserror::Error, Debug)]
pub enum ShiftRenameError {
    #[error(transparent)]
    RenameError(#[from] RenameError),
    #[error("Error while renaming compute-vertex to an index: {0}")]
    ResolveError(#[from] ResolveError),
}

#[cfg(feature = "renaming")]
impl LightMesh {
    pub fn rename_vertex(&mut self, part: &str, swap: Rename<VertexIdRef<'_>>) -> Result<(), ShiftRenameError> {
        if let Some(part) = self.parts.get_mut(part) {
            part.rename_vertex(swap)?;
        }
        Ok(())
    }
    pub fn rename_uv(&mut self, part: &str, swap: Rename<UvIdRef<'_>>) -> Result<(), RenameError> {
        if let Some(part) = self.parts.get_mut(part) {
            part.rename_uv(swap)?;
        }
        Ok(())
    }
    pub fn rename_normal(&mut self, part: &str, swap: Rename<NormalIdRef<'_>>) -> Result<(), ShiftRenameError> {
        if let Some(part) = self.parts.get_mut(part) {
            part.rename_normal(swap)?;
        }
        Ok(())
    }
}

#[cfg(feature = "renaming")]
impl Part {
    pub fn rename_data(&mut self, swap: Rename<&str>) {
        for tri in self.triangles.0.iter_mut() {
            if let Some(mat) = tri.material.as_mut()
                && *mat == swap.from
            {
                *mat = swap.to.to_string();
            }
        }
    }

    pub fn cascade_ids(&mut self, threshold: usize, deltas: CascadeDeltas) {
        let negative = deltas.negative();

        let shift = |id: &mut usize, delta: i64| {
            if negative {
                if *id > threshold {
                    *id = (*id as i64 + delta) as usize;
                }
            } else if *id >= threshold {
                *id += delta as usize;
            }
        };

        for tri in self.triangles.0.iter_mut() {
            for vert in tri.vertices.iter_mut() {
                if let VertexId::Index(i) = &mut vert.vertex {
                    shift(i, deltas.vertex);
                }
                if let UvId::Index(i) = &mut vert.uv {
                    shift(i, deltas.uv);
                }
                if let NormalId::Index(i) = &mut vert.normal {
                    shift(i, deltas.normal);
                }
            }
        }

        self.vertices.compute.for_each_mut(|v| {
            let comp = v.data;
            for id in comp.points.iter_mut() {
                if let VertexId::Index(i) = id {
                    shift(i, deltas.vertex);
                }
            }
        });

        self.normals.compute.for_each_mut(|n| {
            let comp = n.data;
            for id in comp.points.iter_mut() {
                if let VertexId::Index(i) = id {
                    shift(i, deltas.vertex);
                }
            }
        });

    }

    /// Returns mutable references to every matching VertexId in:
    /// `self.vertices.compute{.points}`
    /// `self.normals.compute{.points}`
    /// `self.triangles.0{.vertices}`
    ///
    /// Safety:
    /// The previously listed collections must not be modified
    /// for the lifetime of the returned Vec
    unsafe fn get_detached_vertex_refs<'l>(
        &mut self,
        _lifeline: &'l (),
        target: usize
    ) -> Vec<&'l mut VertexId> {
        let mut refs = Vec::new();

        self.vertices.compute.for_each_mut(|v| {
            for id in v.data.points.iter_mut() {
                if let VertexId::Index(i) = id
                    && *i == target
                {
                    refs.push(unsafe { &mut *(id as *mut _) })
                }
            }
        });

        self.normals.compute.for_each_mut(|n| {
            for id in n.data.points.iter_mut() {
                if let VertexId::Index(i) = id
                    && *i == target
                {
                    refs.push(unsafe { &mut *(id as *mut _) });
                }
            }
        });

        for tri in self.triangles.0.iter_mut() {
            for vert in tri.vertices.iter_mut() {
                if let VertexId::Index(i) = &vert.vertex
                    && *i == target
                {
                    refs.push(unsafe { &mut *(&mut vert.vertex as *mut _) })
                }
            }
        }

        refs
    }

    /// Safety:
    /// `self.triangles` must not move in any way for the lifetime
    /// of the returned Vec.
    unsafe fn get_detached_uv_refs<'l>(
        &mut self,
        _lifeline: &'l (),
        target: usize,
    ) -> Vec<&'l mut UvId> {
        let mut refs = Vec::new();

        for tri in self.triangles.0.iter_mut() {
            for vert in tri.vertices.iter_mut() {
                if let UvId::Index(i) = &vert.uv
                    && *i == target
                {
                    refs.push(unsafe { &mut *(&mut vert.uv as *mut _) });
                }
            }
        }

        refs
    }

    /// Safety:
    /// `self.triangles` must not move in any way for the lifetime
    /// of the returned Vec.
    unsafe fn get_detached_normal_refs<'l>(
        &mut self,
        _lifeline: &'l (),
        target: usize,
    ) -> Vec<&'l mut NormalId> {
        let mut refs = Vec::new();

        for tri in self.triangles.0.iter_mut() {
            for vert in tri.vertices.iter_mut() {
                if let NormalId::Index(i) = &vert.normal
                    && *i == target
                {
                    refs.push(unsafe { &mut *(&mut vert.normal as *mut _) });
                }
            }
        }

        refs
    }

    pub fn rename_vertex(&mut self, swap: Rename<VertexIdRef<'_>>) -> Result<(), ShiftRenameError> {
        if swap.from == swap.to { return Ok(()) }
        let update_vertices = |part: &mut Part| {
            if let VertexIdRef::Named(n) = swap.from {
                for tri in part.triangles.0.iter_mut() {
                    for vert in tri.vertices.iter_mut() {
                        if let VertexId::Named(n2) = &vert.vertex
                            && n2 == n
                        {
                            vert.vertex = swap.to.to_id();
                        }
                    }
                }
                part.vertices.compute.for_each_mut(|v| {
                    let comp = v.data;
                    for vert in comp.points.iter_mut() {
                        if let VertexId::Named(n2) = &vert
                            && n2 == n
                        {
                            *vert = swap.to.to_id();
                        }
                    }
                });
                part.normals.compute.for_each_mut(|norm| {
                    let comp = norm.data;
                    for vert in comp.points.iter_mut() {
                        if let VertexId::Named(n2) = &vert
                            && n2 == n
                        {
                            *vert = swap.to.to_id();
                        }
                    }
                })
            }
        };

        match swap {
            Rename {
                from: VertexIdRef::Named(from),
                to: VertexIdRef::Named(to),
            } => {
                if self.vertices.named.contains(to) || self.vertices.compute.contains(to) {
                    return Err(RenameError::NameTaken.into())
                }
                match self.vertices.named.rename(Rename { from, to }) {
                    Err(RenameError::NotFound) | Ok(()) => {},
                    Err(e) => return Err(e.into()),
                }
                match self.vertices.compute.rename(Rename { from, to }) {
                    Err(RenameError::NotFound) | Ok(()) => {},
                    Err(e) => return Err(e.into()),
                }
                update_vertices(self);
            }
            Rename { from, to } => {
                let lifeline = ();
                let mut to_update = Vec::new();
                let vertex = match from {
                    VertexIdRef::Index(i) => {
                        let vertex = self.vertices.indexed.remove(i);
                        // Safety part 1:
                        // This *does* take references to self.triangles
                        to_update = unsafe { self.get_detached_vertex_refs(&lifeline, i) };
                        // Safety part 2:
                        // This is guaranteed to only modify *different* ids than what
                        // to_update points to.
                        self.cascade_ids(i, CascadeDeltas { vertex: -1, ..Default::default() });
                        vertex
                    }
                    VertexIdRef::Named(n) => {
                        if let Some(vert) = self.vertices.named.shift_remove(n) {
                            vert.data
                        } else if let Some(vert) = self.vertices.compute.get(n) {
                            let res = vert.compute(self)?;
                            self.vertices.compute.shift_remove(n);
                            res
                        } else {
                            Vec3::ZERO
                        }
                    }
                };
                match to {
                    VertexIdRef::Index(i) => {
                        self.cascade_ids(i, CascadeDeltas { vertex: 1, ..Default::default() });
                        self.vertices.indexed.insert(i, vertex);
                    }
                    VertexIdRef::Named(n) => {
                        self.vertices.named.insert(Named { name: n.to_string(), data: vertex });
                    }
                }
                update_vertices(self);
                for id in to_update {
                    // Safety part 3:
                    // the compute collections and the triangles have not moved
                    // since to_update was collected.
                    *id = to.to_id();
                }
            }
        }

        Ok(())
    }

    pub fn rename_uv(&mut self, swap: Rename<UvIdRef<'_>>) -> Result<(), RenameError> {
        if swap.from == swap.to { return Ok(()) }
        let update_uvs = |part: &mut Part| {
            if let UvIdRef::Named(n) = swap.from {
                for tri in part.triangles.0.iter_mut() {
                    for vert in tri.vertices.iter_mut() {
                        if let UvId::Named(n2) = &vert.uv
                            && n == n2
                        {
                            vert.uv = swap.to.to_id();
                        }
                    }
                }
            }
        };

        match swap {
            Rename {
                from: UvIdRef::Named(from),
                to: UvIdRef::Named(to),
            } => {
                match self.uvs.named.rename(Rename { from, to }) {
                    Err(RenameError::NotFound) | Ok(()) => {},
                    Err(e) => return Err(e),
                }
                update_uvs(self);
            }
            Rename { from, to } => {
                let lifeline = ();
                let mut to_update = Vec::new();
                let uv = match from {
                    UvIdRef::Index(i) => {
                        let uv = self.uvs.indexed.remove(i);
                        to_update = unsafe { self.get_detached_uv_refs(&lifeline, i) };
                        self.cascade_ids(i, CascadeDeltas { uv: -1, ..Default::default() });
                        uv
                    }
                    UvIdRef::Named(n) => {
                        self.uvs.named.shift_remove(n).map(|n| n.data).unwrap_or_default()
                    }
                };
                match to {
                    UvIdRef::Index(i) => {
                        self.cascade_ids(i, CascadeDeltas { uv: 1, ..Default::default() });
                        self.uvs.indexed.insert(i, uv);
                    }
                    UvIdRef::Named(n) => {
                        self.uvs.named.insert(Named { name: n.to_string(), data: uv });
                    }
                }
                update_uvs(self);
                for id in to_update {
                    *id = to.to_id();
                }
            }
        }

        Ok(())
    }

    pub fn rename_normal(&mut self, swap: Rename<NormalIdRef<'_>>) -> Result<(), ShiftRenameError> {
        if swap.from == swap.to { return Ok(()) }
        let update_normals = |part: &mut Part| {
            if let NormalIdRef::Named(n) = swap.from {
                for tri in part.triangles.0.iter_mut() {
                    for vert in tri.vertices.iter_mut() {
                        if let NormalId::Named(n2) = &vert.normal
                            && n == n2
                        {
                            vert.normal = swap.to.to_id();
                        }
                    }
                }
            }
        };

        match swap {
            Rename {
                from: NormalIdRef::Named(from),
                to: NormalIdRef::Named(to),
            } => {
                if self.normals.named.contains(to) || self.normals.compute.contains(to) {
                    return Err(RenameError::NameTaken.into())
                }
                match self.normals.named.rename(Rename { from , to }) {
                    Err(RenameError::NotFound) | Ok(()) => {},
                    Err(e) => return Err(e.into()),
                }
                match self.normals.compute.rename(Rename { from, to }) {
                    Err(RenameError::NotFound) | Ok(()) => {},
                    Err(e) => return Err(e.into()),
                }
                update_normals(self);
            }
            Rename { from, to } => {
                let lifeline = ();
                let mut to_update = Vec::new();
                let normal = match from {
                    NormalIdRef::Index(i) => {
                        let normal = self.normals.indexed.remove(i);
                        to_update = unsafe { self.get_detached_normal_refs(&lifeline, i) };
                        self.cascade_ids(i, CascadeDeltas { normal: -1, ..Default::default() });
                        normal
                    }
                    NormalIdRef::Named(n) => {
                        if let Some(norm) = self.normals.named.shift_remove(n) {
                            norm.data
                        } else if let Some(norm) = self.normals.compute.get(n) {
                            let res = norm.compute(self)?;
                            self.normals.compute.shift_remove(n);
                            res
                        } else {
                            Vec3::Y
                        }
                    }
                };
                match to {
                    NormalIdRef::Index(i) => {
                        self.cascade_ids(i, CascadeDeltas { normal: 1, ..Default::default() });
                        self.normals.indexed.insert(i, normal);
                    }
                    NormalIdRef::Named(n) => {
                        self.normals.named.insert(Named { name: n.to_string(), data: normal });
                    }
                }
                update_normals(self);
                for id in to_update {
                    *id = to.to_id();
                }
            }
        }

        Ok(())
    }

    /// Deletes all listed vertices, and deletes all triangles that contain
    /// a deleted vertex, iteratively deletes compute vertices that reference deleted vertices
    pub fn delete_vertices<V, I>(&mut self, ids: V)
    where
        V: AsRef<[I]>,
        for<'a> VertexIdRef<'a>: From<&'a I>,
    {
        let ids = ids.as_ref();
        let mut ids = ids
            .iter()
            .map(|i| VertexIdRef::from(i).to_id())
            .collect::<Vec<_>>();
        let sentinel_name = "\0".to_string();
        let sentinel = VertexId::Named(sentinel_name.clone());
        loop {
            let next = {
                let mut re_check = Vec::new();
                ids.sort_by(|a, b| match (a, b) {
                    (VertexId::Index(a), VertexId::Index(b)) => b.cmp(a),
                    (VertexId::Index(_), VertexId::Named(_)) => Ordering::Less,
                    (VertexId::Named(_), VertexId::Index(_)) => Ordering::Greater,
                    (VertexId::Named(a), VertexId::Named(b)) => b.cmp(a),
                });
                for id in ids {
                    let _ = self.rename_vertex(Rename {
                        from: id.as_id_ref(),
                        to: sentinel.as_id_ref()
                    });
                    let _ = self.vertices.named.shift_remove(&sentinel_name);
                    let _ = self.vertices.compute.shift_remove(&sentinel_name);
                }
                self.triangles.0
                    .retain(|tri| tri.vertices.iter().all(|v| v.vertex != sentinel));
                for Named { name, data } in self.vertices.compute.iter() {
                    if data.points.contains(&sentinel) {
                        re_check.push(VertexId::Named(name.to_string()));
                    }
                }
                self.normals.compute
                    .retain(|_, c| c.points.iter().all(|v| *v == sentinel));
                re_check
            };
            if next.is_empty() {
                break;
            }
            if next.len() == 1
                && let Some([a]) = next.as_array::<1>()
                && *a == sentinel
            {
                break;
            }
            ids = next;
        }

    }

    /// Deletes all listed uvs, and sets references to Index(0)
    pub fn delete_uvs<V, I>(&mut self, ids: V)
    where
        V: AsRef<[I]>,
        for<'a> UvIdRef<'a>: From<&'a I>,
    {
        let sentinel_name = "\0".to_string();
        let sentinel = UvId::Named(sentinel_name.clone());

        let mut ids: Vec<UvIdRef<'_>> = ids.as_ref().iter().map(|id| UvIdRef::from(id)).collect();
        ids.sort_by_key(|id| match id {
            UvIdRef::Index(i) => Reverse(Some(*i)),
            UvIdRef::Named(_) => Reverse(None),
        });
        ids.dedup();

        for id in ids {
            let _ = self.rename_uv(Rename {
                from: id,
                to: sentinel.as_id_ref(),
            });
            let _ = self.uvs.named.shift_remove(&sentinel_name);
        }

        for tri in self.triangles.0.iter_mut() {
            for v in tri.vertices.iter_mut() {
                if v.uv == sentinel {
                    v.uv = UvId::Index(0);
                }
            }
        }
    }

    /// Deletes all listed uvs, and sets references to Index(0)
    pub fn delete_normals<V, I>(&mut self, ids: V)
    where
        V: AsRef<[I]>,
        for<'a> NormalIdRef<'a>: From<&'a I>,
    {
        let sentinel_name = "\0".to_string();
        let sentinel = NormalId::Named(sentinel_name.clone());

        let mut ids: Vec<NormalIdRef<'_>> = ids.as_ref().iter().map(|id| NormalIdRef::from(id)).collect();
        ids.sort_by_key(|id| match id {
            NormalIdRef::Index(i) => Reverse(Some(*i)),
            NormalIdRef::Named(_) => Reverse(None),
        });
        ids.dedup();

        for id in ids {
            let _ = self.rename_normal(Rename {
                from: id,
                to: sentinel.as_id_ref(),
            });
            let _ = self.normals.named.shift_remove(&sentinel_name);
            let _ = self.normals.compute.shift_remove(&sentinel_name);
        }

        for tri in self.triangles.0.iter_mut() {
            for v in tri.vertices.iter_mut() {
                if v.normal == sentinel {
                    v.normal = NormalId::Index(0);
                }
            }
        }
    }

}

impl Triangle {
    #[allow(clippy::too_many_arguments)]
    fn remap(
        &mut self,
        vi: &HashMap<usize, usize>,
        vn: &HashMap<String, String>,
        vc: &HashMap<String, String>,
        ui: &HashMap<usize, usize>,
        un: &HashMap<String, String>,
        ni: &HashMap<usize, usize>,
        nn: &HashMap<String, String>,
        nc: &HashMap<String, String>,
    ) {
        for v in self.vertices.iter_mut() {
            match &mut v.vertex {
                VertexId::Index(i) => *i = *vi.get(i).unwrap_or(i),
                VertexId::Named(n) => *n = vn.get(n).or_else(|| vc.get(n)).unwrap_or(n).clone(),
            }
            match &mut v.uv {
                UvId::Index(i) => *i = *ui.get(i).unwrap_or(i),
                UvId::Named(n) => *n = un.get(n).unwrap_or(n).clone(),
            }
            match &mut v.normal {
                NormalId::Index(i) => *i = *ni.get(i).unwrap_or(i),
                NormalId::Named(n) => *n = nn.get(n).or_else(|| nc.get(n)).unwrap_or(n).clone(),
            }
        }
    }

    fn flip_winding(&mut self) {
        let [a, _, c] = &mut self.vertices;
        swap(a, c);
    }

}

impl Placement {
    pub fn transform(&self) -> Mat4 {
        Mat4::from_translation(self.position)
            * Mat4::from_quat(self.rotation)
            * Mat4::from_scale(self.scale)
    }
}

struct DedupeStage<K, U> {
    updated: U,
    backmap: HashMap<K, K>,
}

fn dedupe_vec<T: ByteHash>(initial: &[T]) -> DedupeStage<usize, Vec<T>> {
    let mut updated = Vec::new();
    let mut remap = ByteHashMap::new();
    let mut backmap = HashMap::default();
    for (i, v) in initial.iter().enumerate() {
        match remap.entry(v) {
            Entry::Vacant(e) => {
                updated.push(v.clone());
                e.insert((v.clone(), updated.len() - 1));
            }
            Entry::Occupied(e) => {
                backmap.insert(i, e.get().1);
            }
        }
    }

    DedupeStage {
        updated,
        backmap,
    }
}

fn dedupe_set<T: ByteHash>(set: &NamedSet<T>) -> DedupeStage<String, NamedSet<T>> {
    let mut updated = NamedSet::new();
    let mut remap = ByteHashMap::new();
    let mut backmap = HashMap::default();

    for Named { name, data } in set.iter() {
        match remap.entry(data) {
            Entry::Vacant(e) => {
                updated.insert(Named { name: name.to_string(), data: data.clone() });
                e.insert((data.clone(), name.to_string()));
            }
            Entry::Occupied(e) => {
                backmap.insert(name.to_string(), e.get().1.clone());
            }
        }
    }

    DedupeStage {
        updated,
        backmap,
    }
}

