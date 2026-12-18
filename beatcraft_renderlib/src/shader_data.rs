use bitfield_struct::bitfield;
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct InstanceData {
    pub clipping_plane: Vec4,
    pub model: Mat4,
    pub colors: [Vec4; 8],
}

#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct GameObjectInstanceData {
    pub clipping_plane: Vec4,
    pub model: Mat4,
    pub color: Vec4,
    pub arc_spline_points: [Vec4; 4],
    pub wall_size: Vec3,
    pub arc_fade_distance: f32,
    pub dissolve: f32,
    pub index: u32,
    pub arrow_dissolve: f32,
    _skipped: f32,
    pub cut_plane: Vec4,
}

const _: () = const {
    assert!(
        size_of::<InstanceData>() == size_of::<GameObjectInstanceData>()
            && align_of::<InstanceData>() == align_of::<GameObjectInstanceData>()
    )
};

#[derive(Copy, Clone, Debug, bytemuck::Zeroable)]
#[repr(i32)]
pub enum RenderPass {
    /// Environment and notes
    Normal = 0,
    /// Lights/lasers
    Bloom = 1,
    /// Lights/lasers
    Bloomfog = 2,
    /// Lights/lasers
    Lights = 3,
    /// Obstacle surfaces
    Obstacle = 4,
    /// Obstacle edge highlights
    ObstacleEdge = 5,
    /// Any object
    Highlight = 6,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, bytemuck::Zeroable)]
#[repr(i32)]
pub enum RenderMode {
    Beatcraft = 0,
    Editor = 1,
    EditorWireFrame = 2,
}

/// Describes a billboard effect.
/// Shader Layout:
/// ```md
///      f0  f1  f2  f3
///   N   ORIGIN   | _
/// N+1    AXIS    | _
/// N+2   NORMAL   | LOCK
/// ```
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct BillboardDescriptor {
    /// the pivot point.
    pub origin: Vec3,
    _skip1: f32,
    /// what axis to rotate around. (ignored when lock_up is true)
    pub axis: Vec3,
    _skip2: f32,
    /// What direction to point at the camera.
    pub normal: Vec3,
    /// Whether to keep the mesh upright instead of being constrained
    /// to the rotation axis.
    pub camera_lock: f32,
}

/// Indicates which color index to use
#[derive(
    Copy,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    bytemuck::Zeroable,
    bytemuck::NoUninit,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(from = "i32", into = "i32")]
#[repr(i32)]
pub enum ColorLayer {
    #[default]
    L0 = 0,
    L1 = 1,
    L2 = 2,
    L3 = 3,
    L4 = 4,
    L5 = 5,
    L6 = 6,
    L7 = 7,
    OutOfBounds = 8,
}

impl From<i32> for ColorLayer {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::L0,
            1 => Self::L1,
            2 => Self::L2,
            3 => Self::L3,
            4 => Self::L4,
            5 => Self::L5,
            6 => Self::L6,
            7 => Self::L7,
            _ => Self::OutOfBounds,
        }
    }
}

impl From<ColorLayer> for i32 {
    fn from(value: ColorLayer) -> Self {
        value as _
    }
}

/// Indicates what render passes the vertex participates in.
#[derive(
    Copy,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    bytemuck::Zeroable,
    bytemuck::NoUninit,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(from = "i32", into = "i32")]
#[repr(i32)]
pub enum MaterialType {
    /// Black physical material, like the runway, or towers.
    /// Samples and mixes with Bloomfog.
    /// Appears in passes: `Normal`
    /// Occludes bloom pass
    #[default]
    Solid = 0,
    /// Lights that match Solid when off, such as on the kaleidoscope spikes.
    /// Appears in passes: `Solid`, `Bloomfog`, `Lights`, `Bloom`
    /// Occludes bloom pass
    SolidLight = 1,
    /// Lights that are invisible when off, such as v2 spinning lights.
    /// Appears in passes: `Bloomfog`, `Lights`, `Bloom`
    TranslucentLight = 2,
    /// Solids that tint based on light color, without emitting it as bloom.
    /// Appears in passes: `Solid`
    /// Occludes bloom pass
    TintedSolid = 3,
    /// For notes; Enables dissolve effects.
    /// Appears in passes: `Solid`
    /// Occludes bloom pass
    Note = 4,
    /// For arrows; Enables dissolve effects.
    /// Appears in passes: `Solid`, `Bloom`
    Arrow = 5,
    /// For obstacles; Enables dissolve and distortion effects.
    /// Appears in passes: `Obstacle`, `ObstacleEdge`
    Obstacle = 6,
    /// For arcs; Enables arc spline vertex repositioning.
    /// Appears in passes: `Solid`, `Bloom`
    Arc = 7,
}

impl From<MaterialType> for i32 {
    fn from(value: MaterialType) -> Self {
        value as _
    }
}

impl From<i32> for MaterialType {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::Solid,
            1 => Self::SolidLight,
            2 => Self::TranslucentLight,
            3 => Self::TintedSolid,
            4 => Self::Note,
            5 => Self::Arrow,
            6 => Self::Obstacle,
            7 => Self::Arc,
            _ => Self::Solid,
        }
    }
}

#[bitfield(u8, order = Msb)]
pub struct WallSides {
    #[bits(4)]
    _padding: u8,
    pub left: bool,
    pub top: bool,
    pub back: bool,
    pub right: bool,
}

#[derive(
    Copy,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    bytemuck::Zeroable,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum ShaderStyle {
    #[serde(skip)]
    #[default]
    None = 0,
    Circle = 1,
}

#[bitfield(u32, order = Msb)]
#[derive(
    PartialEq, Eq, bytemuck::Zeroable, bytemuck::Pod, serde::Serialize, serde::Deserialize,
)]
#[serde(from = "[u32; 1]", into = "[u32; 1]")]
pub struct MaterialFlags {
    /// Intended for spectrogram towers,
    /// forces the render color to solid black.
    pub override_black: bool,
    #[bits(19)]
    reserved: u32,
    /// Intended for the obstacle mesh only,
    /// indicates which vertices to transform
    /// based on the obstacle size.
    #[bits(4)]
    pub wall_sides: WallSides,
    /// Special effects to use.
    /// See ShaderStyle for details
    #[bits(4)]
    pub shader_style: ShaderStyle,
    /// Which billboard to use.
    /// 0 = no billboard,
    /// so the actual used billboard is the one at index-1
    #[bits(4)]
    pub billboard_index: u8,
}

#[derive(Copy, Clone, Debug, PartialEq, bytemuck::NoUninit, bytemuck::Zeroable)]
#[repr(C)]
pub struct MaterialData {
    /// Which color channel the vertex samples from.
    pub color_layer: ColorLayer,
    /// Which material type the vertex is.
    pub material_layer: MaterialType,
    /// Extra data to control vertex behavior in the shader.
    pub flags: MaterialFlags,
}

/// Utility for safely constructing mesh data while
/// keeping lists synchronized and validating that
/// billboards are deduped and don't overflow.
#[derive(Clone, Debug)]
pub struct MeshBuilder {
    /// position.xyz, uv.x
    position_us: Vec<Vec4>,
    /// normal.xyz, uv.y
    normal_vs: Vec<Vec4>,
    /// material settings
    material_data: Vec<MaterialData>,
    /// billboard array (max 15 elements)
    billboards: Vec<BillboardDescriptor>,
}

impl ShaderStyle {
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
    pub const fn as_u8(&self) -> u8 {
        *self as _
    }
    const fn into_bits(self) -> u8 {
        self as _
    }
    const fn from_bits(value: u8) -> Self {
        match value {
            1 => Self::Circle,
            _ => Self::None,
        }
    }
}

impl InstanceData {
    pub fn new(clipping_plane: Vec4, model: Mat4, colors: [Vec4; 8]) -> Self {
        Self {
            clipping_plane,
            model,
            colors,
        }
    }

    pub fn with_highlight(mut self, color: Vec4) -> Self {
        self.colors[0] = color;
        self
    }
}

impl GameObjectInstanceData {
    pub fn new(
        clipping_plane: Vec4,
        model: Mat4,
        color: Vec4,
        wall_size: Vec3,
        dissolve: f32,
        index: u32,
        cut_plane: Vec4,
    ) -> Self {
        Self {
            clipping_plane,
            model,
            color,
            arc_spline_points: Default::default(),
            wall_size,
            arc_fade_distance: Default::default(),
            dissolve,
            index,
            arrow_dissolve: Default::default(),
            _skipped: Default::default(),
            cut_plane,
        }
    }

    pub fn color_note(
        clipping_plane: Vec4,
        model: Mat4,
        color: Vec4,
        dissolve: f32,
        arrow_dissolve: f32,
        index: u32,
        cut_plane: Vec4,
    ) -> Self {
        Self {
            clipping_plane,
            model,
            color,
            arc_spline_points: Default::default(),
            wall_size: Default::default(),
            arc_fade_distance: Default::default(),
            dissolve,
            index,
            arrow_dissolve,
            _skipped: Default::default(),
            cut_plane,
        }
    }

    pub fn bomb_note(
        clipping_plane: Vec4,
        model: Mat4,
        color: Vec4,
        dissolve: f32,
        index: u32,
        cut_plane: Vec4,
    ) -> Self {
        Self::color_note(clipping_plane, model, color, dissolve, 0., index, cut_plane)
    }

    pub fn obstacle(
        clipping_plane: Vec4,
        model: Mat4,
        color: Vec4,
        dissolve: f32,
        index: u32,
        wall_size: Vec3,
    ) -> Self {
        Self::new(
            clipping_plane,
            model,
            color,
            wall_size,
            dissolve,
            index,
            Vec4::ZERO,
        )
    }

    pub fn arc(
        clipping_plane: Vec4,
        model: Mat4,
        color: Vec4,
        points: [Vec3; 4],
        dissolve: f32,
        index: u32,
        fade_distance: f32,
    ) -> Self {
        Self {
            clipping_plane,
            model,
            color,
            arc_spline_points: points.map(|v| v.extend(0.)),
            wall_size: Vec3::ZERO,
            arc_fade_distance: fade_distance,
            dissolve,
            index,
            arrow_dissolve: 0.2, // arc thickness
            _skipped: Default::default(),
            cut_plane: Vec4::ZERO,
        }
    }

    pub fn into_data(self) -> InstanceData {
        self.into()
    }
}

impl BillboardDescriptor {
    pub fn new(origin: Vec3, axis: Vec3, normal: Vec3, camera_lock: bool) -> Self {
        Self {
            origin,
            _skip1: Default::default(),
            axis,
            _skip2: Default::default(),
            normal,
            camera_lock: if camera_lock { 1. } else { 0. },
        }
    }
}

impl MaterialData {
    pub const fn empty() -> Self {
        Self {
            color_layer: ColorLayer::L0,
            material_layer: MaterialType::Solid,
            flags: MaterialFlags::new(),
        }
    }
    pub fn new(
        color_layer: ColorLayer,
        material_layer: MaterialType,
        flags: MaterialFlags,
    ) -> Self {
        Self {
            color_layer,
            material_layer,
            flags,
        }
    }
    pub fn with_color_layer(mut self, layer: ColorLayer) -> Self {
        self.color_layer = layer;
        self
    }
    pub fn with_material(mut self, material: MaterialType) -> Self {
        self.material_layer = material;
        self
    }
    pub fn with_flags(mut self, flags: MaterialFlags) -> Self {
        self.flags = flags;
        self
    }
}

impl From<InstanceData> for GameObjectInstanceData {
    fn from(value: InstanceData) -> Self {
        // Safety: .*InstanceData types have matching layouts
        unsafe { std::mem::transmute::<InstanceData, Self>(value) }
    }
}

impl From<GameObjectInstanceData> for InstanceData {
    fn from(value: GameObjectInstanceData) -> Self {
        // Safety: .*InstanceData types have matching layouts
        unsafe { std::mem::transmute::<GameObjectInstanceData, Self>(value) }
    }
}

impl From<RenderPass> for i32 {
    fn from(value: RenderPass) -> Self {
        // Safety: RenderPass is repr(i32)
        unsafe { std::mem::transmute::<RenderPass, i32>(value) }
    }
}

impl From<RenderMode> for i32 {
    fn from(value: RenderMode) -> Self {
        // Safety: RenderMode is repr(i32)
        unsafe { std::mem::transmute::<RenderMode, i32>(value) }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum MeshError {
    #[error("too many unique billboards, only 15 are allowed")]
    TooManyBillboards,
}

impl MeshBuilder {
    /// Adds a new vertex.
    /// If a billboard is provided and there is space available,
    /// the material_data will be updated with the index.
    pub fn add_vertex(
        &mut self,
        vertex: Vec3,
        normal: Vec3,
        uv: Vec2,
        mut material_data: MaterialData,
        billboard: Option<BillboardDescriptor>,
    ) -> Result<(), MeshError> {
        let pos_u = vertex.extend(uv.x);
        let norm_v = normal.extend(uv.y);

        if let Some(billboard) = billboard {
            if let Some(idx) = self
                .billboards
                .iter()
                .enumerate()
                .find_map(|(i, b)| if *b == billboard { Some(i) } else { None })
            {
                material_data.flags.set_billboard_index(idx as u8 + 1);
            } else if self.billboards.len() < 15 {
                self.billboards.push(billboard);
                material_data
                    .flags
                    .set_billboard_index(self.billboards.len() as u8);
            } else {
                return Err(MeshError::TooManyBillboards);
            }
        }

        self.position_us.push(pos_u);
        self.normal_vs.push(norm_v);
        self.material_data.push(material_data);

        Ok(())
    }

    /// returns frozen lists of data, ready to be uploaded to the GPU
    pub fn finalize(
        self,
    ) -> MeshData {
        MeshData {
            positon_us: Box::from(self.position_us),
            normal_vs: Box::from(self.normal_vs),
            material_data: Box::from(self.material_data),
            billboards: Box::from(self.billboards),
        }
    }
}

/// Holds data ready to upload to the GPU
#[derive(Clone, PartialEq, Debug)]
pub struct MeshData {
    pub positon_us: Box<[Vec4]>,
    pub normal_vs: Box<[Vec4]>,
    pub material_data: Box<[MaterialData]>,
    pub billboards: Box<[BillboardDescriptor]>,
}

impl BitOr for WallSides {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        WallSides::from_bits(self.into_bits() | rhs.into_bits())
    }
}
impl BitAnd for WallSides {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        WallSides::from_bits(self.into_bits() & rhs.into_bits())
    }
}

impl From<[u32; 1]> for MaterialFlags {
    fn from(value: [u32; 1]) -> Self {
        let [x] = value;
        x.into()
    }
}

impl From<MaterialFlags> for [u32; 1] {
    fn from(value: MaterialFlags) -> Self {
        [value.into()]
    }
}

impl MaterialFlags {
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }
}

impl BitOr<WallSides> for MaterialFlags {
    type Output = Self;
    fn bitor(self, rhs: WallSides) -> Self::Output {
        self.with_wall_sides(self.wall_sides() | rhs)
    }
}

impl BitAnd<WallSides> for MaterialFlags {
    type Output = Self;
    fn bitand(self, rhs: WallSides) -> Self::Output {
        self.with_wall_sides(self.wall_sides() & rhs)
    }
}

impl BitOr for MaterialFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self::from_bits(self.into_bits() | rhs.into_bits())
    }
}

impl BitAnd for MaterialFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Self::from_bits(self.into_bits() & rhs.into_bits())
    }
}

impl BitOrAssign<WallSides> for MaterialFlags {
    fn bitor_assign(&mut self, rhs: WallSides) {
        *self = *self | rhs
    }
}

impl BitAndAssign<WallSides> for MaterialFlags {
    fn bitand_assign(&mut self, rhs: WallSides) {
        *self = *self & rhs
    }
}

impl BitOrAssign for MaterialFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs
    }
}

impl BitAndAssign for MaterialFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        *self = *self & rhs
    }
}
