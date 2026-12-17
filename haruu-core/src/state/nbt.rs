use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum SerNbtTag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    StringTag(String),
    ListTag(Vec<u32>),
    Compound(Vec<(String, u32)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerNbtTree {
    pub root: u32,
    pub tags: Vec<SerNbtTag>,
}

impl From<&NbtTree> for SerNbtTree {
    fn from(tree: &NbtTree) -> Self {
        let tags = tree
            .tags
            .iter()
            .map(|t| match t {
                NbtTag::Byte(v) => SerNbtTag::Byte(*v),
                NbtTag::Short(v) => SerNbtTag::Short(*v),
                NbtTag::Int(v) => SerNbtTag::Int(*v),
                NbtTag::Long(v) => SerNbtTag::Long(*v),
                NbtTag::Float(v) => SerNbtTag::Float(*v),
                NbtTag::Double(v) => SerNbtTag::Double(*v),
                NbtTag::ByteArray(v) => SerNbtTag::ByteArray(v.clone()),
                NbtTag::StringTag(v) => SerNbtTag::StringTag(v.clone()),
                NbtTag::ListTag(v) => SerNbtTag::ListTag(v.clone()),
                NbtTag::Compound(v) => SerNbtTag::Compound(
                    v.iter().map(|e| (e.key.clone(), e.value)).collect(),
                ),
                NbtTag::IntArray(v) => SerNbtTag::IntArray(v.clone()),
                NbtTag::LongArray(v) => SerNbtTag::LongArray(v.clone()),
            })
            .collect();
        Self {
            root: tree.root,
            tags,
        }
    }
}

impl From<&SerNbtTree> for NbtTree {
    fn from(tree: &SerNbtTree) -> Self {
        use pumpkin_plugin_api::common::NbtEntry;
        let tags = tree
            .tags
            .iter()
            .map(|t| match t {
                SerNbtTag::Byte(v) => NbtTag::Byte(*v),
                SerNbtTag::Short(v) => NbtTag::Short(*v),
                SerNbtTag::Int(v) => NbtTag::Int(*v),
                SerNbtTag::Long(v) => NbtTag::Long(*v),
                SerNbtTag::Float(v) => NbtTag::Float(*v),
                SerNbtTag::Double(v) => NbtTag::Double(*v),
                SerNbtTag::ByteArray(v) => NbtTag::ByteArray(v.clone()),
                SerNbtTag::StringTag(v) => NbtTag::StringTag(v.clone()),
                SerNbtTag::ListTag(v) => NbtTag::ListTag(v.clone()),
                SerNbtTag::Compound(v) => NbtTag::Compound(
                    v.iter()
                        .map(|(k, val)| NbtEntry {
                            key: k.clone(),
                            value: *val,
                        })
                        .collect(),
                ),
                SerNbtTag::IntArray(v) => NbtTag::IntArray(v.clone()),
                SerNbtTag::LongArray(v) => NbtTag::LongArray(v.clone()),
            })
            .collect();
        Self {
            root: tree.root,
            tags,
        }
    }
}
