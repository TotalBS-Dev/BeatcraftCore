use std::collections::HashMap;
use std::fmt::Display;
use std::ops::Not;
use std::path::PathBuf;

use glam::{Quat, Vec2, Vec3, Vec4};
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::shader_data::{ColorLayer, MaterialFlags, MaterialType, ShaderStyle};
use bs_mapping_data::easing::Easing;
use crate::light_mesh::Vertex;

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone, Hash)]
#[serde(untagged)]
pub enum VertexId {
    Index(usize),
    Named(String),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum VertexIdRef<'s> {
    Index(usize),
    Named(&'s str),
}

impl VertexId {
    pub fn as_id_ref(&self) -> VertexIdRef<'_> {
        self.into()
    }
}

impl<'s> VertexIdRef<'s> {
    pub fn as_id_ref(self) -> Self {
        self
    }

    pub fn to_id(self) -> VertexId {
        match self {
            Self::Index(i) => VertexId::Index(i),
            Self::Named(n) => VertexId::Named(n.to_string()),
        }
    }
}

impl<'s> PartialEq<VertexIdRef<'s>> for &VertexId {
    fn eq(&self, other: &VertexIdRef<'s>) -> bool {
        VertexIdRef::from(*self) == *other
    }
}

impl<'s> PartialEq<&VertexId> for VertexIdRef<'s> {
    fn eq(&self, other: &&VertexId) -> bool {
        VertexIdRef::from(*other) == *self
    }
}

impl<'s> PartialEq<VertexIdRef<'s>> for VertexId {
    fn eq(&self, other: &VertexIdRef<'s>) -> bool {
        VertexIdRef::from(self) == *other
    }
}

impl<'s> PartialEq<VertexId> for VertexIdRef<'s> {
    fn eq(&self, other: &VertexId) -> bool {
        VertexIdRef::from(other) == *self
    }
}


impl<'s> From<&'s VertexId> for VertexIdRef<'s> {
    fn from(value: &'s VertexId) -> Self {
        match value {
            VertexId::Index(i) => Self::Index(*i),
            VertexId::Named(n) => Self::Named(n),
        }
    }
}

impl Display for VertexId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VertexId::Index(i) => i.fmt(f),
            VertexId::Named(n) => n.fmt(f),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone, Hash)]
#[serde(untagged)]
pub enum UvId {
    Index(usize),
    Named(String),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum UvIdRef<'s> {
    Index(usize),
    Named(&'s str),
}

impl UvId {
    pub fn as_id_ref(&self) -> UvIdRef<'_> {
        self.into()
    }
}

impl<'s> UvIdRef<'s> {
    pub fn as_id_ref(self) -> Self {
        self
    }

    pub fn to_id(self) -> UvId {
        match self {
            Self::Index(i) => UvId::Index(i),
            Self::Named(n) => UvId::Named(n.to_string()),
        }
    }
}

impl<'s> PartialEq<UvIdRef<'s>> for &UvId {
    fn eq(&self, other: &UvIdRef<'s>) -> bool {
        UvIdRef::from(*self) == *other
    }
}

impl<'s> PartialEq<&UvId> for UvIdRef<'s> {
    fn eq(&self, other: &&UvId) -> bool {
        UvIdRef::from(*other) == *self
    }
}

impl<'s> PartialEq<UvIdRef<'s>> for UvId {
    fn eq(&self, other: &UvIdRef<'s>) -> bool {
        UvIdRef::from(self) == *other
    }
}

impl<'s> PartialEq<UvId> for UvIdRef<'s> {
    fn eq(&self, other: &UvId) -> bool {
        UvIdRef::from(other) == *self
    }
}

impl<'s> From<&'s UvId> for UvIdRef<'s> {
    fn from(value: &'s UvId) -> Self {
        match value {
            UvId::Index(i) => Self::Index(*i),
            UvId::Named(n) => Self::Named(n),
        }
    }
}

impl Display for UvId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UvId::Index(i) => i.fmt(f),
            UvId::Named(n) => n.fmt(f),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone, Hash)]
#[serde(untagged)]
pub enum NormalId {
    Index(usize),
    Named(String),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum NormalIdRef<'s> {
    Index(usize),
    Named(&'s str),
}

impl NormalId {
    pub fn as_id_ref(&self) -> NormalIdRef<'_> {
        self.into()
    }
}

impl<'s> NormalIdRef<'s> {
    pub fn as_id_ref(self) -> Self {
        self
    }

    pub fn to_id(self) -> NormalId {
        match self {
            Self::Index(i) => NormalId::Index(i),
            Self::Named(n) => NormalId::Named(n.to_string()),
        }
    }
}

impl<'s> PartialEq<NormalIdRef<'s>> for &NormalId {
    fn eq(&self, other: &NormalIdRef<'s>) -> bool {
        NormalIdRef::from(*self) == *other
    }
}

impl<'s> PartialEq<&NormalId> for NormalIdRef<'s> {
    fn eq(&self, other: &&NormalId) -> bool {
        NormalIdRef::from(*other) == *self
    }
}

impl<'s> PartialEq<NormalIdRef<'s>> for NormalId {
    fn eq(&self, other: &NormalIdRef<'s>) -> bool {
        NormalIdRef::from(self) == *other
    }
}

impl<'s> PartialEq<NormalId> for NormalIdRef<'s> {
    fn eq(&self, other: &NormalId) -> bool {
        NormalIdRef::from(other) == *self
    }
}

impl<'s> From<&'s NormalId> for NormalIdRef<'s> {
    fn from(value: &'s NormalId) -> Self {
        match value {
            NormalId::Index(i) => Self::Index(*i),
            NormalId::Named(n) => Self::Named(n),
        }
    }
}

impl Display for NormalId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NormalId::Index(i) => i.fmt(f),
            NormalId::Named(n) => n.fmt(f),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum VertRefData {
    Full(VertexId, UvId, NormalId, Option<MaterialFlags>),
    WithUv(VertexId, UvId, Option<MaterialFlags>),
    Bare(VertexId, Option<MaterialFlags>),
}

impl VertRefData {
    pub fn take_all(
        self,
    ) -> (
        VertexId,
        Option<UvId>,
        Option<NormalId>,
        Option<MaterialFlags>,
    ) {
        match self {
            Self::Full(v, u, n, flags) => (v, Some(u), Some(n), flags),
            Self::WithUv(v, u, flags) => (v, Some(u), None, flags),
            Self::Bare(v, flags) => (v, None, None, flags),
        }
    }

    pub fn resolve(self, defaults: &(UvId, NormalId)) -> Vertex {
        let (v, u, n, f) = self.take_all();
        Vertex {
            vertex: v,
            uv: u.unwrap_or_else(|| defaults.0.clone()),
            normal: n.unwrap_or_else(|| defaults.1.clone()),
            flags: f.unwrap_or_default(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct TriangleData {
    pub verts: [VertRefData; 3],
    pub mat: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone)]
pub struct StateSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uv: Option<UvId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal: Option<NormalId>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
pub enum TriangleEntry {
    Triangle(#[serde(with = "triangle_data_serde")] TriangleData),
    StateSet(StateSet),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ComputeVertexData {
    pub points: [VertexId; 2],
    #[serde(default, skip_serializing_if = "Easing::is_linear")]
    pub function: Easing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct ComputeNormalData {
    pub points: [VertexId; 3],
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct PartData {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vertices: Vec<Vec3>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub named_vertices: IndexMap<String, Vec3>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub compute_vertices: IndexMap<String, ComputeVertexData>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uvs: Vec<Vec2>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub named_uvs: IndexMap<String, Vec2>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub normals: Vec<Vec3>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub named_normals: IndexMap<String, Vec3>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub compute_normals: IndexMap<String, ComputeNormalData>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub triangles: Vec<TriangleEntry>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BillboardData {
    pub origin: Vec3,
    pub axis: Vec3,
    pub normal: Vec3,
    #[serde(default, skip_serializing_if = "Not::not")]
    pub camera_lock: bool,
}

impl Default for BillboardData {
    fn default() -> Self {
        Self {
            origin: Vec3::ZERO,
            axis: Vec3::Y,
            normal: Vec3::NEG_Z,
            camera_lock: false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ShaderSettingsData {
    #[serde(default, skip_serializing_if = "ShaderStyle::is_none")]
    pub style: ShaderStyle,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PlacementData {
    pub part: String,
    #[serde(default, skip_serializing_if = "is_default_position")]
    pub position: Vec3,
    #[serde(default, skip_serializing_if = "is_default_rotation")]
    pub rotation: Quat,
    #[serde(default = "default_scale", skip_serializing_if = "is_default_scale")]
    pub scale: Vec3,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billboard: Option<BillboardData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_settings: Option<ShaderSettingsData>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub remap_data: IndexMap<String, String>,
}

fn default_scale() -> Vec3 {
    Vec3::ONE
}

fn is_default_position(p: &Vec3) -> bool {
    *p == Vec3::ZERO
}

fn is_default_rotation(r: &Quat) -> bool {
    *r == Quat::IDENTITY
}

fn is_default_scale(s: &Vec3) -> bool {
    *s == Vec3::ONE
}

#[derive(Serialize, Deserialize, Debug, Copy, Clone, Default)]
#[serde(default)]
pub struct MaterialData {
    pub material: MaterialType,
    pub texture: u8,
    pub color: ColorLayer,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MeshType {
    #[default]
    Environment,
    Saber,
    Note,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default)]
#[serde(try_from = "usize", into = "usize")]
pub struct FormatMarker<const N: usize>;

impl<const N: usize> TryFrom<usize> for FormatMarker<N> {
    type Error = &'static str;
    fn try_from(value: usize) -> Result<Self, Self::Error> {
        if value == N {
            Ok(Self)
        } else {
            Err("incorrect version")
        }
    }
}

impl<const N: usize> From<FormatMarker<N>> for usize {
    fn from(_value: FormatMarker<N>) -> Self {
        N
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct LightMeshData {
    pub mesh_format: FormatMarker<1>,
    #[serde(default, rename = "type")]
    pub mesh_type: MeshType,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub parts: IndexMap<String, PartData>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mesh: Vec<PlacementData>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub textures: IndexMap<u8, String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub data: IndexMap<String, MaterialData>,
    #[serde(skip_serializing_if = "Not::not")]
    pub cull: bool,
    #[serde(skip_serializing_if = "Clone::clone")]
    pub bloom_pass: bool,
    #[serde(skip_serializing_if = "Clone::clone")]
    pub mirror_pass: bool,
    #[serde(skip_serializing_if = "Clone::clone")]
    pub solid_pass: bool,
    #[serde(skip_serializing_if = "BloomfogStyle::is_default")]
    pub bloomfog_style: BloomfogStyle,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "u32", into = "u32")]
#[repr(u32)]
pub enum BloomfogStyle {
    #[default]
    BloomOnly = 0,
    Everything = 1,
    Nothing = 2,
}

impl From<u32> for BloomfogStyle {
    fn from(value: u32) -> Self {
        match value {
            0 => Self::BloomOnly,
            1 => Self::Everything,
            2 => Self::Nothing,
            _ => Self::Nothing,
        }
    }
}

impl From<BloomfogStyle> for u32 {
    fn from(value: BloomfogStyle) -> Self {
        value as _
    }
}

impl BloomfogStyle {
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::BloomOnly)
    }
}

impl Default for LightMeshData {
    fn default() -> Self {
        Self {
            mesh_format: FormatMarker,
            mesh_type: MeshType::default(),
            credits: Vec::new(),
            parts: IndexMap::new(),
            mesh: Vec::new(),
            textures: IndexMap::new(),
            data: IndexMap::new(),
            cull: true,
            bloom_pass: true,
            mirror_pass: true,
            solid_pass: true,
            bloomfog_style: Default::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum EventGroup {
    #[default]
    #[serde(skip_serializing)]
    None,
    #[serde(rename = "outer-ring")]
    OuterRing,
    #[serde(rename = "inner-ring")]
    InnerRing,
    #[serde(rename = "left-spinning")]
    LeftSpinning,
    #[serde(rename = "right-spinning")]
    RightSpinning,
}

impl EventGroup {
    pub fn is_none(&self) -> bool {
        *self == EventGroup::None
    }
}

#[derive(Debug, Default, Clone)]
pub enum TypeData {
    Spinning {
        axis: Vec3,
    },
    Rings {
        angles: Vec<f32>,
        deltas: Vec<f32>,
        starts: Option<[f32; 4]>,
    },
    #[default]
    None,
}

#[derive(Debug, Clone)]
pub struct IdList<T: Copy> {
    pub ids: [Option<T>; 8],
    length: usize,
}

impl<T: Copy> Default for IdList<T> {
    fn default() -> Self {
        Self {
            ids: [None; 8],
            length: 0,
        }
    }
}

impl<T: Copy> IdList<T> {
    pub fn push(&mut self, t: T) -> Option<()> {
        if self.length == 8 {
            None
        } else {
            self.ids[self.length] = Some(t);
            self.length += 1;
            Some(())
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.length == 0 {
            None
        } else {
            let out = self.ids[self.length - 1].take();
            self.length -= 1;
            out
        }
    }

    pub fn len(&self) -> usize {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn get(&self, i: usize) -> Option<T> {
        if i > 7 { None } else { self.ids[i] }
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        if i > 7 { None } else { self.ids[i].as_mut() }
    }

    pub fn list(&self) -> &[Option<T>; 8] {
        &self.ids
    }

    pub fn list_mut(&mut self) -> &mut [Option<T>; 8] {
        &mut self.ids
    }
}

impl<'de> Deserialize<'de> for IdList<(LightGroup, usize)> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let elements = Vec::<LightIdElement>::deserialize(deserializer)?;
        let mut ids = [const { None }; 8];
        let mut current_group: Option<LightGroup> = None;
        let mut length = 0;

        for elem in elements {
            match elem {
                LightIdElement::GroupName(g) => current_group = Some(g),
                LightIdElement::Id(id) => {
                    let group = current_group
                        .ok_or_else(|| de::Error::custom("id before any group name"))?;
                    if length >= 8 {
                        return Err(de::Error::custom("more than 8 ids"));
                    }
                    ids[length] = Some((group, id as usize));
                    length += 1;
                }
            }
        }

        Ok(IdList { ids, length })
    }
}

impl Serialize for IdList<(LightGroup, usize)> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut elements: Vec<LightIdElement> = Vec::new();
        let mut last_group: Option<&LightGroup> = None;

        for (group, id) in self.ids.iter().filter_map(|x| x.as_ref()) {
            if last_group.is_none_or(|g| g != group) {
                elements.push(LightIdElement::GroupName(*group));
                last_group = Some(group);
            }
            elements.push(LightIdElement::Id(*id as u32));
        }

        elements.serialize(serializer)
    }
}

#[derive(Serialize, Deserialize, Debug, Copy, Clone, PartialEq, Eq)]
#[serde(untagged)]
pub enum LightIdElement {
    GroupName(LightGroup),
    Id(u32),
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightGroup {
    #[serde(rename = "left-lasers", alias = "left-lights")]
    LeftLasers,
    #[serde(rename = "right-lasers", alias = "right-lights")]
    RightLasers,
    #[serde(rename = "center-lasers", alias = "center-light")]
    CenterLasers,
    #[serde(rename = "back-lasers", alias = "back-lights")]
    BackLasers,
    #[serde(rename = "ring-lights", alias = "ring-laseers")]
    RingLights,
}

impl LightGroup {
    pub fn name(&self) -> &'static str {
        match self {
            LightGroup::LeftLasers => "left-lights",
            LightGroup::RightLasers => "right-lights",
            LightGroup::CenterLasers => "center-lights",
            LightGroup::BackLasers => "back-lights",
            LightGroup::RingLights => "ring-lights",
        }
    }

    pub fn iter_all() -> impl Iterator<Item = Self> {
        [
            Self::LeftLasers,
            Self::RightLasers,
            Self::CenterLasers,
            Self::BackLasers,
            Self::RingLights,
        ]
        .into_iter()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct EnvPlacementData {
    #[serde(rename = "type", skip_serializing_if = "EventGroup::is_none")]
    pub typ: EventGroup,
    #[serde(skip_serializing_if = "IdList::is_empty")]
    pub ids: IdList<(LightGroup, usize)>,
    #[serde(skip_serializing_if = "is_vec_zero")]
    pub position: Vec3,
    #[serde(skip_serializing_if = "is_vec_zero")]
    pub offset: Vec3,
    #[serde(skip_serializing_if = "u_is_1")]
    pub count: u32,
    #[serde(default, skip_serializing_if = "is_quat_identity")]
    pub rotation: Quat,
    #[serde(rename = "rotation-offset", skip_serializing_if = "is_quat_identity")]
    pub rotation_offset: Quat,
    #[serde(skip_serializing_if = "is_quat_identity")]
    pub orientation: Quat,
    #[serde(
        rename = "orientation-offset",
        skip_serializing_if = "is_quat_identity"
    )]
    pub orientation_offset: Quat,
    #[serde(rename = "id-step", skip_serializing_if = "Vec::is_empty")]
    pub id_step: Vec<i32>,
    #[serde(flatten)]
    pub type_data: TypeData,
}

fn u_is_1(u: &u32) -> bool {
    *u == 1
}

impl Default for EnvPlacementData {
    fn default() -> Self {
        Self {
            typ: Default::default(),
            ids: Default::default(),
            position: Default::default(),
            offset: Default::default(),
            count: 1,
            rotation: Default::default(),
            rotation_offset: Default::default(),
            orientation: Default::default(),
            orientation_offset: Default::default(),
            id_step: Default::default(),
            type_data: Default::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum EnvMeshData {
    MultiPlacement { placements: Vec<EnvPlacementData> },
    SinglePlacement(Box<EnvPlacementData>),
    None,
}

impl From<Vec<EnvPlacementData>> for EnvMeshData {
    fn from(mut value: Vec<EnvPlacementData>) -> Self {
        match value.len() {
            0 => Self::None,
            1 => Self::SinglePlacement(Box::new(value.pop().unwrap())),
            _ => Self::MultiPlacement { placements: value },
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Default, Copy, Clone)]
pub struct CameraData {
    pub target: Vec3,
    pub dist: f32,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum TowerStyle {
    #[default]
    #[serde(rename = "cuboid")]
    Cuboid,
}

impl TowerStyle {
    pub fn name(&self) -> &'static str {
        "cuboid"
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct SpectrogramData {
    #[serde(skip_serializing_if = "is_vec_zero")]
    pub position: Vec3,
    #[serde(skip_serializing_if = "is_quat_identity")]
    pub rotation: Quat,
    #[serde(skip_serializing_if = "is_vec_zero")]
    pub offset: Vec3,
    #[serde(skip_serializing_if = "i_is_127")]
    pub count: u32,
    pub style: TowerStyle,
    #[serde(rename = "half-split", skip_serializing_if = "Clone::clone")]
    pub half_split: bool,
    #[serde(rename = "level-modifier", skip_serializing_if = "f_is_1")]
    pub level_modifier: f32,
    #[serde(rename = "base-height", skip_serializing_if = "f_is_0")]
    pub base_height: f32,
    #[serde(skip_serializing_if = "Easing::is_linear")]
    pub easing: Easing,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirror: Option<Vec4>,
}
#[inline]
fn i_is_127(v: &u32) -> bool {
    *v == 127
}
#[inline]
fn f_is_1(v: &f32) -> bool {
    *v == 1.
}
#[inline]
fn f_is_0(v: &f32) -> bool {
    *v == 0.
}

impl Default for SpectrogramData {
    fn default() -> Self {
        Self {
            position: Default::default(),
            rotation: Default::default(),
            offset: Default::default(),
            count: 127,
            style: TowerStyle::Cuboid,
            half_split: true,
            level_modifier: 1.,
            base_height: 1.,
            easing: Easing::linear(),
            mirror: None,
        }
    }
}

fn is_vec_zero(v: &Vec3) -> bool {
    *v == Vec3::ZERO
}

fn is_quat_identity(q: &Quat) -> bool {
    q.is_near_identity()
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
pub struct EnvData {
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub layout: IndexMap<String, EnvMeshData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<String>,
    #[serde(rename = "fog-heights", skip_serializing_if = "Option::is_none")]
    pub fog_heights: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spectrogram: Option<SpectrogramData>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
pub struct SessionData {
    pub env_path: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub mesh_paths: HashMap<String, PathBuf>,
    pub camera: CameraData,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub texture_paths: HashMap<String, PathBuf>,
    #[serde(default)]
    pub mirror_path: Option<PathBuf>,

    #[serde(default, skip)]
    pub env: Option<EnvData>,
}

impl Serialize for EnvMeshData {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            EnvMeshData::None => {
                // Serialize as empty object {}
                let map = serializer.serialize_map(Some(0))?;
                map.end()
            }
            EnvMeshData::MultiPlacement { placements } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("placements", placements)?;
                map.end()
            }
            EnvMeshData::SinglePlacement(data) => data.serialize(serializer),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyObject {}

impl<'de> Deserialize<'de> for EnvMeshData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Variants are tried from top to bottom
        #[derive(Deserialize)]
        #[serde(untagged, expecting = "an empty object, a placement, or `placements`")]
        enum Repr {
            Empty(EmptyObject),
            Multi { placements: Vec<EnvPlacementData> },
            Single(Box<EnvPlacementData>),
        }

        Ok(match Repr::deserialize(deserializer)? {
            Repr::Empty(_) => EnvMeshData::None,
            Repr::Multi { placements } => EnvMeshData::MultiPlacement { placements },
            Repr::Single(data) => EnvMeshData::SinglePlacement(data),
        })
    }
}

impl Serialize for TypeData {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            TypeData::None => {
                let map = serializer.serialize_map(Some(0))?;
                map.end()
            }
            TypeData::Spinning { axis } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("axis", axis)?;
                map.end()
            }
            TypeData::Rings {
                angles,
                deltas,
                starts,
            } => {
                let len = if starts.is_some() { 3 } else { 2 };
                let mut map = serializer.serialize_map(Some(len))?;
                map.serialize_entry("angles", angles)?;
                map.serialize_entry("deltas", deltas)?;
                if let Some(s) = starts {
                    map.serialize_entry("starts", s)?;
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for TypeData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(
            untagged,
            expecting = "an empty object, `axis`, or `angles` and `deltas`"
        )]
        enum Repr {
            Spinning {
                axis: Vec3,
            },
            Rings {
                angles: Vec<f32>,
                deltas: Vec<f32>,
                starts: Option<[f32; 4]>,
            },
            Empty(EmptyObject),
        }

        Ok(match Repr::deserialize(deserializer)? {
            Repr::Spinning { axis } => TypeData::Spinning { axis },
            Repr::Rings {
                angles,
                deltas,
                starts,
            } => TypeData::Rings {
                angles,
                deltas,
                starts,
            },
            Repr::Empty(_) => TypeData::None,
        })
    }
}

mod triangle_data_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{MaterialFlags, NormalId, TriangleData, UvId, VertRefData, VertexId};

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    pub(crate) enum Id {
        String(String),
        Usize(usize),
    }

    impl From<&VertexId> for Id {
        fn from(value: &VertexId) -> Self {
            match value {
                VertexId::Index(i) => Self::Usize(*i),
                VertexId::Named(n) => Self::String(n.clone()),
            }
        }
    }

    impl From<&UvId> for Id {
        fn from(value: &UvId) -> Self {
            match value {
                UvId::Index(i) => Self::Usize(*i),
                UvId::Named(n) => Self::String(n.clone()),
            }
        }
    }

    impl From<&NormalId> for Id {
        fn from(value: &NormalId) -> Self {
            match value {
                NormalId::Index(i) => Self::Usize(*i),
                NormalId::Named(n) => Self::String(n.clone()),
            }
        }
    }

    impl From<Id> for VertexId {
        fn from(value: Id) -> Self {
            match value {
                Id::String(n) => VertexId::Named(n),
                Id::Usize(u) => VertexId::Index(u),
            }
        }
    }

    impl From<Id> for UvId {
        fn from(value: Id) -> Self {
            match value {
                Id::String(n) => UvId::Named(n),
                Id::Usize(u) => UvId::Index(u),
            }
        }
    }

    impl From<Id> for NormalId {
        fn from(value: Id) -> Self {
            match value {
                Id::String(n) => NormalId::Named(n),
                Id::Usize(u) => NormalId::Index(u),
            }
        }
    }

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    pub(crate) enum IdInner {
        Full(
            Id,
            Id,
            Id,
            #[serde(default, skip_serializing_if = "Option::is_none")] Option<MaterialFlags>,
        ),
        Uv(
            Id,
            Id,
            #[serde(default, skip_serializing_if = "Option::is_none")] Option<MaterialFlags>,
        ),
        BareFlagged(
            Id,
            #[serde(default, skip_serializing_if = "Option::is_none")] Option<MaterialFlags>,
        ),
        Bare(Id),
    }

    impl From<&VertRefData> for IdInner {
        fn from(value: &VertRefData) -> Self {
            match value {
                VertRefData::Full(vert_id, uv_id, normal_id, flags) => IdInner::Full(
                    Id::from(vert_id),
                    Id::from(uv_id),
                    Id::from(normal_id),
                    *flags,
                ),
                VertRefData::WithUv(vert_id, uv_id, flags) => {
                    IdInner::Uv(Id::from(vert_id), Id::from(uv_id), *flags)
                }
                VertRefData::Bare(n, flags) => match flags {
                    Some(f) if !f.is_empty() => IdInner::BareFlagged(Id::from(n), *flags),
                    _ => IdInner::Bare(Id::from(n)),
                },
            }
        }
    }

    impl From<IdInner> for VertRefData {
        fn from(value: IdInner) -> Self {
            match value {
                IdInner::Full(v, u, n, flags) => {
                    VertRefData::Full(v.into(), u.into(), n.into(), flags)
                }
                IdInner::Uv(v, u, flags) => VertRefData::WithUv(v.into(), u.into(), flags),
                IdInner::BareFlagged(v, flags) => VertRefData::Bare(v.into(), flags),
                IdInner::Bare(v) => VertRefData::Bare(v.into(), None),
            }
        }
    }

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum TriData {
        WithMat([IdInner; 4]),
        Tri([IdInner; 3]),
    }

    impl From<&TriangleData> for TriData {
        fn from(t: &TriangleData) -> Self {
            if let Some(mat) = &t.mat
                && *mat != "default"
            {
                TriData::WithMat([
                    (&t.verts[0]).into(),
                    (&t.verts[1]).into(),
                    (&t.verts[2]).into(),
                    IdInner::Bare(Id::String(mat.to_string())),
                ])
            } else {
                TriData::Tri([
                    (&t.verts[0]).into(),
                    (&t.verts[1]).into(),
                    (&t.verts[2]).into(),
                ])
            }
        }
    }

    impl From<TriData> for TriangleData {
        fn from(value: TriData) -> Self {
            match value {
                TriData::WithMat([a, b, c, IdInner::Bare(Id::String(mat))]) => TriangleData {
                    verts: [a.into(), b.into(), c.into()],
                    mat: Some(mat),
                },
                TriData::Tri([a, b, c]) => TriangleData {
                    verts: [a.into(), b.into(), c.into()],
                    mat: None,
                },
                _ => unreachable!("Material can only be IdInner::Bare(Id::String)"),
            }
        }
    }

    pub(crate) fn serialize<S: Serializer>(t: &TriangleData, s: S) -> Result<S::Ok, S::Error> {
        TriData::from(t).serialize(s)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<TriangleData, D::Error> {
        Ok(TriData::deserialize(d)?.into())
    }
}

#[cfg(test)]
mod data_tests {
    use anyhow::anyhow;
    use indexmap::indexmap;
    use serde_json::Value;

    use super::*;

    #[test]
    fn test_deserialize() -> anyhow::Result<()> {
        let test_mesh = r#"{"mesh_format":1,"type":"environment","credits":["Beatcraft","Westbot"],"parts":{"pyramid":{"vertices":[[-17.700596,28.231575,-14.543207],[30.21221,9.23326,-1.9934044],[17.28521,9.8936615,25.153717],[-13.4603405,6.676776,27.809048]],"named_vertices":{"v0":[0.0,0.0,10.0],"v1":[10.0,0.0,10.0],"v2":[0.0,0.0,0.0],"v4":[5.0,-5.0,5.0],"v3":[10.0,0.0,0.0]},"uvs":[[0.01,0.01],[0.01,0.49],[0.49,0.01]],"named_uvs":{"test_uv1":[0.0,0.0],"test_uv2":[1.0,1.0],"test_uv3":[0.0,1.0]},"named_normals":{"up":[0.0,1.0,0.0]},"compute_normals":{"xp":["v4","v3","v1"],"zp":["v1","v0","v4"],"xn":["v0","v2","v4"],"zn":["v2","v3","v4"],"norm1":[1,0,2],"norm2":[3,2,0]},"triangles":[{"normal":"up"},["v0",["v1",1],["v2",2]],["v3",["v2",1],["v1",2]],{"normal":"norm2"},[3,[2,1],[0,2]],{"normal":"norm1"},[1,[0,1],[2,2]],{"normal":"xn"},["v2",["v4",1],["v0",2]],{"normal":"zp"},["v4",["v1",1],["v0",2]],{"normal":"xp"},["v1",["v4",1],["v3",2]],{"normal":"zn"},["v3",["v4",1],["v2",2]]]},"part1":{"vertices":[[-1.0,-1.0,-1.0],[1.0,-1.0,1.0],[1.0,-1.0,-1.0],[-1.0,-1.0,1.0],[-1.0,1.0,-1.0],[-1.0,1.0,1.0],[1.0,1.0,1.0],[1.0,1.0,-1.0]],"named_vertices":{"v0":[0.0,0.0,10.0],"v1":[10.0,0.0,10.0],"v2":[0.0,0.0,0.0]},"uvs":[[0.01,0.01],[0.01,0.49],[0.49,0.01]],"named_normals":{"up":[0.0,1.0,0.0]},"triangles":[{"normal":"up"},["v2","v0","v1"],{"normal":0},[6,1,7],[2,7,1],[7,2,4],[0,4,2],[4,0,5],[3,5,0],[3,2,1],[2,3,0],[1,6,3],[5,3,6],[7,5,6],[5,7,4]]},"potato":{"vertices":[[3.0,3.0,-3.0],[-3.0,3.0,-3.0],[-3.0,3.0,3.0],[3.0,3.0,3.0],[-3.0,-3.0,3.0],[-3.0,-3.0,-3.0],[3.0,-3.0,-3.0],[3.0,-3.0,3.0]],"triangles":[{},[7,2,4],[2,7,3],[6,3,7],[3,6,0],[5,0,6],[0,5,1],[4,1,5],[1,4,2],[1,3,0],[3,1,2],[4,6,7],[6,4,5]]}},"mesh":[{"part":"pyramid","position":[-0.2626783,27.3,19.378094],"rotation":[0.5891447,0.0,0.0,0.80802757]},{"part":"pyramid","position":[-16.513256,1.0288339,1.2116001],"rotation":[0.0,0.0,0.5076889,0.8615405]},{"part":"pyramid","position":[11.802921,7.007907,6.620357],"rotation":[0.0,0.0,-0.4417066,0.8971596]},{"part":"pyramid","position":[-4.5344915,18.1,-0.4055302],"rotation":[-0.28401536,0.0,0.0,0.95881975]},{"part":"part1"},{"part":"potato","position":[2.5,0.2,-21.8]}],"textures":{"1":"beatcraft:textures/block/black_mirror.png","2":"beatcraft:textures/gameplay_objects/arrow.png"},"data":{"default":{"material":0,"texture":1,"color":0}},"cull":true,"bloom_pass":false,"mirror_pass":false,"solid_pass":false}"#;
        let _setup: Value = serde_json::from_str(test_mesh)?;

        let data = serde_json::to_string(&_setup)?;

        println!("{}", serde_json::to_string_pretty(&_setup)?);

        let value: LightMeshData = serde_json::from_str(&data)?;

        let json = serde_json::to_string(&value)?;

        println!("{}", serde_json::to_string_pretty(&value)?);

        if json == data {
            Ok(())
        } else {
            Err(anyhow!("\n{data}\n!=\n{json}"))
        }
    }

    #[test]
    fn test_ser() -> anyhow::Result<()> {
        let value = LightMeshData {
            mesh_format: FormatMarker,
            mesh_type: Default::default(),
            credits: vec!["Westbot".to_string()],
            parts: indexmap! {
                "part0".to_string() => PartData {
                    vertices: vec![],
                    named_vertices: indexmap!{},
                    compute_vertices: indexmap!{},
                    uvs: vec![],
                    named_uvs: indexmap!{},
                    normals: vec![],
                    named_normals: indexmap!{},
                    compute_normals: indexmap!{},
                    triangles: vec![
                        TriangleEntry::StateSet(StateSet {
                            uv: Some(UvId::Index(0)),
                            normal: Some(NormalId::Named("up".to_string()))
                        }),
                        TriangleEntry::Triangle(TriangleData {
                            verts: [
                                VertRefData::Bare(VertexId::Named("v0".to_string()), None),
                                VertRefData::WithUv(VertexId::Named("v1".to_string()), UvId::Index(1), None),
                                VertRefData::WithUv(VertexId::Named("v2".to_string()), UvId::Index(2), None),
                            ],
                            mat: None
                        })
                    ]
                }
            },
            mesh: vec![],
            textures: indexmap! {
                1 => "Test".to_string(),
                2 => "blah".to_string(),
            },
            data: IndexMap::new(),
            cull: false,
            bloom_pass: true,
            mirror_pass: true,
            solid_pass: true,
            bloomfog_style: BloomfogStyle::default().into(),
        };

        let json = serde_json::to_string(&value)?;

        let val: LightMeshData = serde_json::from_str(&json)?;

        println!("{json} {val:#?}");
        Ok(())
    }
}
