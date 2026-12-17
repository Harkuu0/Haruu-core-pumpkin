use std::collections::HashMap;

pub(super) enum Nbt {
    Byte(i8),
    Int(i32),
    String(String),
    List(Vec<Nbt>),
    Compound(Vec<(&'static str, Nbt)>),
}

impl Nbt {
    pub(super) fn type_id(&self) -> u8 {
        match self {
            Self::Byte(_) => 1,
            Self::Int(_) => 3,
            Self::String(_) => 8,
            Self::List(_) => 9,
            Self::Compound(_) => 10,
        }
    }

    pub(super) fn write_data(&self, out: &mut Vec<u8>) {
        match self {
            Self::Byte(value) => out.push(*value as u8),
            Self::Int(value) => out.extend_from_slice(&value.to_be_bytes()),
            Self::String(value) => write_nbt_string(out, value),
            Self::List(values) => {
                let elem_type = values.first().map_or(0, Nbt::type_id);
                out.push(elem_type);
                out.extend_from_slice(&(values.len() as i32).to_be_bytes());
                for value in values {
                    value.write_data(out);
                }
            }
            Self::Compound(entries) => {
                for (key, value) in entries {
                    out.push(value.type_id());
                    write_nbt_string(out, key);
                    value.write_data(out);
                }
                out.push(0);
            }
        }
    }
}

fn write_nbt_string(out: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    out.extend_from_slice(bytes);
}

pub(super) fn text_component(text: &str, color: Option<&str>) -> Nbt {
    let mut entries = vec![("text", Nbt::String(text.to_string()))];
    if let Some(color) = color {
        entries.push(("color", Nbt::String(color.to_string())));
    }
    Nbt::Compound(entries)
}

pub(super) fn text_input(key: &'static str, label: &str, _placeholder: &str) -> Nbt {
    Nbt::Compound(vec![
        ("type", Nbt::String("minecraft:text".to_string())),
        ("key", Nbt::String(key.to_string())),
        ("label", text_component(label, Some("yellow"))),
        ("width", Nbt::Int(260)),
        ("label_visible", Nbt::Byte(1)),
        ("initial", Nbt::String(String::new())),
        ("max_length", Nbt::Int(64)),
    ])
}


struct NbtReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> NbtReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_u8(&mut self) -> Option<u8> {
        let value = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }

    fn read_u16(&mut self) -> Option<u16> {
        let bytes = self.data.get(self.pos..self.pos + 2)?;
        self.pos += 2;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn read_i32(&mut self) -> Option<i32> {
        let bytes = self.data.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn skip(&mut self, amount: usize) -> Option<()> {
        let end = self.pos.checked_add(amount)?;
        if end > self.data.len() {
            return None;
        }
        self.pos = end;
        Some(())
    }

    fn read_nbt_string(&mut self) -> Option<String> {
        let len = self.read_u16()? as usize;
        let bytes = self.data.get(self.pos..self.pos + len)?;
        self.pos += len;
        std::str::from_utf8(bytes).ok().map(str::to_string)
    }

    fn skip_payload(&mut self, tag_type: u8, depth: usize) -> Option<()> {
        if depth > 16 {
            return None;
        }
        match tag_type {
            1 => self.skip(1),
            2 => self.skip(2),
            3 | 5 => self.skip(4),
            4 | 6 => self.skip(8),
            7 => {
                let len = self.read_i32()?;
                if len < 0 {
                    return None;
                }
                self.skip(len as usize)
            }
            8 => self.read_nbt_string().map(|_| ()),
            9 => {
                let elem_type = self.read_u8()?;
                let len = self.read_i32()?;
                if len < 0 {
                    return None;
                }
                for _ in 0..len {
                    self.skip_payload(elem_type, depth + 1)?;
                }
                Some(())
            }
            10 => loop {
                let entry_type = self.read_u8()?;
                if entry_type == 0 {
                    return Some(());
                }
                self.read_nbt_string()?;
                self.skip_payload(entry_type, depth + 1)?;
            },
            11 => {
                let len = self.read_i32()?;
                if len < 0 {
                    return None;
                }
                self.skip((len as usize).checked_mul(4)?)
            }
            12 => {
                let len = self.read_i32()?;
                if len < 0 {
                    return None;
                }
                self.skip((len as usize).checked_mul(8)?)
            }
            _ => None,
        }
    }
}

pub(super) fn parse_compound_strings(bytes: &[u8]) -> Option<HashMap<String, String>> {
    let mut reader = NbtReader::new(bytes);
    let first = *bytes.first()?;
    if first == 10 {
        reader.pos = 1;
    } else if first == 0 {
        return None;
    }
    let mut out = HashMap::new();
    loop {
        let entry_type = reader.read_u8()?;
        if entry_type == 0 {
            break;
        }
        let name = reader.read_nbt_string()?;
        if entry_type == 8 {
            let value = reader.read_nbt_string()?;
            out.insert(name, value);
        } else {
            reader.skip_payload(entry_type, 1)?;
        }
    }
    Some(out)
}

