use quick_xml::events::Event;
use quick_xml::reader::Reader;
use std::fs;

/// Represents a group of consecutive fields that should be bit-packed together
#[derive(Debug, Clone)]
struct BitGroup {
    fields: Vec<FieldDef>,
    total_bits: usize,
    total_bytes: usize,
}

#[derive(Debug)]
struct LlrpDef {
    messages: Vec<MessageDef>,
    parameters: Vec<ParameterDef>,
    enumerations: Vec<EnumDef>,
    choices: Vec<ChoiceDef>,
}

#[derive(Debug)]
struct ChoiceDef {
    name: String,
    options: Vec<String>, // List of parameter types this choice can be
}

#[derive(Debug)]
struct MessageDef {
    name: String,
    type_num: String,
    fields: Vec<FieldDef>,
    parameters: Vec<ParameterRef>,
}

#[derive(Debug)]
struct ParameterDef {
    name: String,
    type_num: String,
    fields: Vec<FieldDef>,
    parameters: Vec<ParameterRef>,
}

#[derive(Debug, Clone)]
struct FieldDef {
    name: String,
    field_type: String, // For reserved fields, this stores the bit count
    #[allow(dead_code)]
    format: Option<String>,
    is_reserved: bool,
    bit_count: usize, // Number of bits this field occupies
}

#[derive(Debug, Clone)]
struct ParameterRef {
    param_type: String,
    repeat: String, // "1", "0-1", "0-N", "1-N"
}

#[derive(Debug)]
struct EnumDef {
    name: String,
    entries: Vec<EnumEntry>,
}

#[derive(Debug)]
struct EnumEntry {
    name: String,
    value: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=specs/llrp-1x0-def-extended.xml");
    
    // Read and parse XML file
    println!("cargo:warning=Parsing LLRP definition...");
    let xml_content = fs::read_to_string("specs/llrp-1x0-def-extended.xml")
        .expect("Failed to read LLRP XML definition");
    
    let llrp_def = parse_llrp_def(&xml_content)?;
    
    // Print summary
    println!("cargo:warning=✅ Parsed {} messages", llrp_def.messages.len());
    println!("cargo:warning=✅ Parsed {} parameters", llrp_def.parameters.len());
    println!("cargo:warning=✅ Parsed {} enumerations", llrp_def.enumerations.len());
    
    // Print first few messages for validation
    println!("cargo:warning=");
    println!("cargo:warning=Sample messages:");
    for msg in llrp_def.messages.iter().take(5) {
        println!("cargo:warning=  - {} (type: {})", msg.name, msg.type_num);
    }
    
    // Generate minimal types.rs
    let output = generate_types(&llrp_def);
    fs::write("src/types.rs", output)?;
    println!("cargo:warning=✅ Generated src/types.rs");
    
    // Generate decode helpers
    let helpers_output = generate_decode_helpers(&llrp_def);
    fs::write("src/decode_helpers.rs", helpers_output)?;
    println!("cargo:warning=✅ Generated src/decode_helpers.rs");
    
    Ok(())
}

fn parse_llrp_def(xml_content: &str) -> Result<LlrpDef, Box<dyn std::error::Error>> {
    let mut reader = Reader::from_str(xml_content);
    reader.trim_text(true);
    
    let mut messages = Vec::new();
    let mut parameters = Vec::new();
    let mut enumerations = Vec::new();
    let mut choices = Vec::new();

    let mut buf = Vec::new();
    let mut current_message: Option<MessageDef> = None;
    let mut current_parameter: Option<ParameterDef> = None;
    let mut current_enum: Option<EnumDef> = None;
    let mut current_choice: Option<ChoiceDef> = None;
    
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                match e.name().as_ref() {
                    b"messageDefinition" => {
                        let mut name = String::new();
                        let mut type_num = String::new();
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            match attr.key.as_ref() {
                                b"name" => name = String::from_utf8_lossy(&attr.value).to_string(),
                                b"typeNum" => type_num = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        
                        if !name.is_empty() && !type_num.is_empty() {
                            current_message = Some(MessageDef {
                                name,
                                type_num,
                                fields: Vec::new(),
                                parameters: Vec::new(),
                            });
                        }
                    }
                    b"parameterDefinition" => {
                        let mut name = String::new();
                        let mut type_num = String::new();
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            match attr.key.as_ref() {
                                b"name" => name = String::from_utf8_lossy(&attr.value).to_string(),
                                b"typeNum" => type_num = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        
                        if !name.is_empty() && !type_num.is_empty() {
                            current_parameter = Some(ParameterDef {
                                name,
                                type_num,
                                fields: Vec::new(),
                                parameters: Vec::new(),
                            });
                        }
                    }
                    b"enumerationDefinition" => {
                        let mut name = String::new();
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            if attr.key.as_ref() == b"name" {
                                name = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        
                        current_enum = Some(EnumDef {
                            name,
                            entries: Vec::new(),
                        });
                    }
                    b"choiceDefinition" => {
                        let mut name = String::new();
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            if attr.key.as_ref() == b"name" {
                                name = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        
                        if !name.is_empty() {
                            current_choice = Some(ChoiceDef {
                                name,
                                options: Vec::new(),
                            });
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                match e.name().as_ref() {
                    b"field" => {
                        let mut name = String::new();
                        let mut field_type = String::new();
                        let mut format = None;
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            match attr.key.as_ref() {
                                b"name" => name = String::from_utf8_lossy(&attr.value).to_string(),
                                b"type" => field_type = String::from_utf8_lossy(&attr.value).to_string(),
                                b"format" => format = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                _ => {}
                            }
                        }
                        
                        if !name.is_empty() && !field_type.is_empty() {
                            let bit_count = get_bit_count(&field_type);
                            let field = FieldDef { name, field_type, format, is_reserved: false, bit_count };
                            
                            if let Some(ref mut msg) = current_message {
                                msg.fields.push(field.clone());
                            } else if let Some(ref mut param) = current_parameter {
                                param.fields.push(field);
                            }
                        }
                    }
                    b"parameter" | b"choice" => {
                        let mut param_type = String::new();
                        let mut repeat = String::from("1"); // Default to required
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            match attr.key.as_ref() {
                                b"type" => param_type = String::from_utf8_lossy(&attr.value).to_string(),
                                b"repeat" => repeat = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        
                        if !param_type.is_empty() {
                            // If inside a choice definition, add to options
                            if let Some(ref mut choice) = current_choice {
                                choice.options.push(param_type.clone());
                            }
                            
                            // If inside message/parameter, add as parameter reference
                            let param_ref = ParameterRef { param_type, repeat };
                            
                            if let Some(ref mut msg) = current_message {
                                msg.parameters.push(param_ref.clone());
                            } else if let Some(ref mut param) = current_parameter {
                                param.parameters.push(param_ref);
                            }
                        }
                    }
                    b"reserved" => {
                        let mut bit_count = String::new();
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            if attr.key.as_ref() == b"bitCount" {
                                bit_count = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        
                        if !bit_count.is_empty() {
                            let bits = bit_count.parse::<usize>().unwrap_or(0);
                            let field = FieldDef {
                                name: String::new(), // Reserved fields have no name
                                field_type: bit_count,
                                format: None,
                                is_reserved: true,
                                bit_count: bits,
                            };
                            
                            if let Some(ref mut msg) = current_message {
                                msg.fields.push(field.clone());
                            } else if let Some(ref mut param) = current_parameter {
                                param.fields.push(field);
                            }
                        }
                    }
                    b"entry" if current_enum.is_some() => {
                        let mut name = String::new();
                        let mut value = String::new();
                        
                        for attr in e.attributes() {
                            let attr = attr?;
                            match attr.key.as_ref() {
                                b"name" => name = String::from_utf8_lossy(&attr.value).to_string(),
                                b"value" => value = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        
                        if let Some(ref mut enum_def) = current_enum {
                            if !name.is_empty() && !value.is_empty() {
                                enum_def.entries.push(EnumEntry { name, value });
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                match e.name().as_ref() {
                    b"messageDefinition" => {
                        if let Some(msg) = current_message.take() {
                            messages.push(msg);
                        }
                    }
                    b"parameterDefinition" => {
                        if let Some(param) = current_parameter.take() {
                            parameters.push(param);
                        }
                    }
                    b"enumerationDefinition" => {
                        if let Some(enum_def) = current_enum.take() {
                            enumerations.push(enum_def);
                        }
                    }
                    b"choiceDefinition" => {
                        if let Some(choice) = current_choice.take() {
                            choices.push(choice);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("Error parsing XML at position {}: {:?}", reader.buffer_position(), e).into()),
            _ => {}
        }
        buf.clear();
    }
    
    Ok(LlrpDef {
        messages,
        parameters,
        enumerations,
        choices,
    })
}

fn generate_types(def: &LlrpDef) -> String {
    let mut output = String::new();
    
    output.push_str("// Auto-generated from llrp-1x0-def.xml - DO NOT EDIT\n\n");
    output.push_str("use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};\n");
    output.push_str("use crate::{LlrpError, Result};\n");
    output.push_str("use std::io::{Read, Write};\n\n");
    
    // Generate parameter type registry
    output.push_str("// ============ PARAMETER TYPE HELPERS ============\n\n");
    output.push_str("/// Read a parameter header (type + length) from the stream\n");
    output.push_str("pub fn read_parameter_header<R: Read>(reader: &mut R) -> Result<(u16, u16)> {\n");
    output.push_str("    let header = reader.read_u16::<BigEndian>()?;\n");
    output.push_str("    let param_type = header & 0x03FF; // Lower 10 bits\n");
    output.push_str("    let length = reader.read_u16::<BigEndian>()?;\n");
    output.push_str("    Ok((param_type, length))\n");
    output.push_str("}\n\n");
    
    output.push_str("/// Try to peek at the next parameter type without consuming\n");
    output.push_str("pub fn peek_parameter_type<R: Read>(_reader: &mut R) -> Option<u16> {\n");
    output.push_str("    // This is a simplified version - proper implementation would use a buffered reader\n");
    output.push_str("    None // TODO: implement proper peeking\n");
    output.push_str("}\n\n");
    
    // Generate message structs
    output.push_str("// ============ MESSAGES ============\n\n");
    for msg in &def.messages {
        let struct_name = to_pascal_case(&msg.name);
        let type_num = msg.type_num.parse::<u16>().unwrap_or(0);
        
        // Generate struct
        output.push_str("#[derive(Debug, Clone)]\n");
        output.push_str(&format!("pub struct {} {{\n", struct_name));
        
        // Add simple fields (skip reserved fields - they don't appear in struct)
        for field in &msg.fields {
            if !field.is_reserved {
                let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                let rust_type = map_llrp_type_to_rust(&field.field_type);
                output.push_str(&format!("    pub {}: {},\n", field_name, rust_type));
            }
        }
        
        // Add parameter fields
        for param in &msg.parameters {
            let field_name = to_snake_case(&param.param_type);
            let rust_type = map_parameter_to_rust_type(&param.param_type, &param.repeat, &msg.name, &def.choices);
            output.push_str(&format!("    pub {}: {},\n", field_name, rust_type));
        }
        
        output.push_str("}\n\n");
        
        // Generate impl
        output.push_str(&format!("impl {} {{\n", struct_name));
        output.push_str(&format!("    pub const TYPE_NUM: u16 = {};\n", type_num));
        output.push_str(&format!("    pub const NAME: &'static str = \"{}\";\n\n", msg.name));
        
        // Generate byte_length method
        let has_content = !msg.fields.is_empty() || !msg.parameters.is_empty();
        output.push_str("    pub fn byte_length(&self) -> usize {\n");
        if has_content {
            output.push_str("        let mut length = 10; // Message header\n");
            
            // Group fields for bit packing
            let field_chunks = group_fields_for_packing(&msg.fields);
            
            // Add field lengths
            for chunk in &field_chunks {
                match chunk {
                    FieldChunk::Single(field) => {
                        if !field.is_reserved {
                            let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                            output.push_str(&generate_byte_length_field(&field_name, &field.field_type, field.is_reserved, &field.field_type));
                        } else {
                            // Skip - reserved bits are handled in bit groups or separately
                            output.push_str(&generate_byte_length_field("", &field.field_type, field.is_reserved, &field.field_type));
                        }
                    }
                    FieldChunk::BitPacked(group) => {
                        output.push_str(&generate_byte_length_bitgroup(group));
                    }
                }
            }
            
            // Add parameter lengths
            for param in &msg.parameters {
                let field_name = to_snake_case(&param.param_type);
                let param_type = to_pascal_case(&param.param_type);
                let rust_type = map_parameter_to_rust_type(&param.param_type, &param.repeat, &msg.name, &def.choices);
                let is_llrp_parameter_vec = rust_type == "Vec<LlrpParameter>";
                output.push_str(&generate_byte_length_parameter(&field_name, &param_type, &param.repeat, is_llrp_parameter_vec, &def.choices));
            }
            
            output.push_str("        length\n");
        } else {
            output.push_str("        10 // Message header only\n");
        }
        output.push_str("    }\n\n");
        
        // Generate encode method
        output.push_str("    pub fn encode<W: Write>(&self, writer: &mut W, message_id: u32) -> Result<()> {\n");
        output.push_str("        // Write LLRP message header (10 bytes)\n");
        output.push_str("        let version = 1u16 << 10; // Version 1 for LLRP 1.0.1 (bits 0-2, shifted to position)\n");
        output.push_str(&format!("        let type_num = Self::TYPE_NUM & 0x03FF; // 10-bit type\n"));
        output.push_str("        let header = version | type_num; // [3-bit version][10-bit type][3-bit reserved]\n");
        output.push_str("        writer.write_u16::<BigEndian>(header)?;\n");
        output.push_str("        let length = self.byte_length() as u32;\n");
        output.push_str("        writer.write_u32::<BigEndian>(length)?;\n");
        output.push_str("        writer.write_u32::<BigEndian>(message_id)?;\n");
        output.push_str("        \n");
        
        // Group fields for bit packing
        let field_chunks = group_fields_for_packing(&msg.fields);
        
        // Encode fields (with bit packing)
        for chunk in &field_chunks {
            match chunk {
                FieldChunk::Single(field) => {
                    if !field.is_reserved {
                        let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                        output.push_str(&generate_encode_field(&field_name, &field.field_type, field.is_reserved, &field.field_type));
                    } else {
                        // Standalone reserved field
                        output.push_str(&generate_encode_field("", &field.field_type, field.is_reserved, &field.field_type));
                    }
                }
                FieldChunk::BitPacked(group) => {
                    output.push_str(&generate_encode_bitgroup(group));
                }
            }
        }
        
        // Encode nested parameters
        for param in &msg.parameters {
            let field_name = to_snake_case(&param.param_type);
            let param_type = to_pascal_case(&param.param_type);
            let rust_type = map_parameter_to_rust_type(&param.param_type, &param.repeat, &msg.name, &def.choices);
            let is_llrp_parameter_vec = rust_type == "Vec<LlrpParameter>";
            output.push_str(&generate_encode_parameter(&field_name, &param_type, &param.repeat, is_llrp_parameter_vec, &def.choices));
        }
        
        output.push_str("        Ok(())\n");
        output.push_str("    }\n\n");
        
        // Generate decode method
        output.push_str("    pub fn decode<R: Read>(reader: &mut R) -> Result<(Self, u32)> {\n");
        output.push_str("        // Read LLRP message header (10 bytes)\n");
        output.push_str("        let header = reader.read_u16::<BigEndian>()?;\n");
        output.push_str("        let version = (header >> 10) & 0x07; // Extract 3-bit version\n");
        output.push_str("        let msg_type = header & 0x03FF; // Extract 10-bit type\n");
        output.push_str("        \n");
        output.push_str("        if version != 1 {\n");
        output.push_str("            return Err(LlrpError::InvalidData(format!(\"Unsupported LLRP version: {} (expected 1 for LLRP 1.0.1)\", version)));\n");
        output.push_str("        }\n");
        output.push_str(&format!("        if msg_type != Self::TYPE_NUM {{\n"));
        output.push_str(&format!("            return Err(LlrpError::InvalidData(format!(\"Expected message type {{}}, got {{}}\", Self::TYPE_NUM, msg_type)));\n"));
        output.push_str("        }\n");
        output.push_str("        \n");
        output.push_str("        let length = reader.read_u32::<BigEndian>()?;\n");
        output.push_str("        let message_id = reader.read_u32::<BigEndian>()?;\n");
        output.push_str("        let data_length = (length as usize).saturating_sub(10); // Subtract header size\n");
        output.push_str("        \n");
        output.push_str("        // Read message data into buffer\n");
        output.push_str("        let mut data = vec![0u8; data_length];\n");
        output.push_str("        reader.read_exact(&mut data)?;\n");
        output.push_str("        let mut data_reader = &data[..];\n");
        output.push_str("        let data_reader = &mut data_reader; // Make mutable reference for Read trait\n");
        output.push_str("        \n");
        
        // Group fields for bit packing
        let field_chunks = group_fields_for_packing(&msg.fields);
        
        // Decode fields (with bit packing) from data_reader
        for chunk in &field_chunks {
            match chunk {
                FieldChunk::Single(field) => {
                    if !field.is_reserved {
                        let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                        let decode_code = generate_decode_field(&field_name, &field.field_type, field.is_reserved, &field.field_type);
                        let decode_code = decode_code
                            .replace("reader.read", "data_reader.read")
                            .replace("reader)?", "data_reader)?");
                        output.push_str(&decode_code);
                    } else {
                        // Standalone reserved field
                        let decode_code = generate_decode_field("", &field.field_type, field.is_reserved, &field.field_type);
                        let decode_code = decode_code
                            .replace("reader.read", "data_reader.read")
                            .replace("reader)?", "data_reader)?");
                        output.push_str(&decode_code);
                    }
                }
                FieldChunk::BitPacked(group) => {
                    output.push_str(&generate_decode_bitgroup(group));
                }
            }
        }
        
        // Decode nested parameters from data_reader
        for param in &msg.parameters {
            let field_name = to_snake_case(&param.param_type);
            let param_type = to_pascal_case(&param.param_type);
            let rust_type = map_parameter_to_rust_type(&param.param_type, &param.repeat, &msg.name, &def.choices);
            let is_boxed = rust_type.contains("Box<");
            let is_llrp_parameter_vec = rust_type == "Vec<LlrpParameter>";
            
            if is_llrp_parameter_vec {
                // Special handling for Vec<LlrpParameter> - use dynamic dispatch
                output.push_str(&format!("        let mut {} = Vec::new();\n", field_name));
                output.push_str("        while !data_reader.is_empty() {\n");
                output.push_str("            match crate::decode_next_parameter(data_reader) {\n");
                output.push_str(&format!("                Ok(param) => {}.push(param),\n", field_name));
                output.push_str("                Err(_) => break,\n");
                output.push_str("            }\n");
                output.push_str("        }\n");
            } else {
                let decode_code = generate_decode_parameter(&field_name, &param_type, &param.repeat, is_boxed);
                let decode_code = decode_code
                    .replace("decode(reader)", "decode(data_reader)")
                    .replace("decode(reader)", "decode(data_reader)");
                output.push_str(&decode_code);
            }
        }
        
        output.push_str("        // Validate all message data was consumed\n");
        output.push_str("        if !data_reader.is_empty() {\n");
        output.push_str("            return Err(LlrpError::InvalidData(\n");
        output.push_str(&format!("                format!(\"Message {} data not fully consumed: {{}} bytes remaining\", data_reader.len())\n", msg.name));
        output.push_str("            ));\n");
        output.push_str("        }\n");
        output.push_str("        \n");
        output.push_str("        Ok((Self {\n");
        for field in &msg.fields {
            if !field.is_reserved {
                let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                output.push_str(&format!("            {},\n", field_name));
            }
        }
        for param in &msg.parameters {
            let field_name = to_snake_case(&param.param_type);
            output.push_str(&format!("            {},\n", field_name));
        }
        output.push_str("        }, message_id))\n");
        output.push_str("    }\n");
        
        output.push_str("}\n\n");
    }
    
    // Generate parameter structs
    output.push_str("// ============ PARAMETERS ============\n\n");
    for param in &def.parameters {
        let struct_name = to_pascal_case(&param.name);
        let type_num = param.type_num.parse::<u16>().unwrap_or(0);
        let is_tv = is_tv_parameter(type_num);
        
        // Generate struct
        output.push_str("#[derive(Debug, Clone)]\n");
        output.push_str(&format!("pub struct {} {{\n", struct_name));
        
        // Add simple fields (skip reserved fields - they don't appear in struct)
        for field in &param.fields {
            if !field.is_reserved {
                let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                let rust_type = map_llrp_type_to_rust(&field.field_type);
                output.push_str(&format!("    pub {}: {},\n", field_name, rust_type));
            }
        }
        
        // Add parameter fields
        for nested_param in &param.parameters {
            let field_name = to_snake_case(&nested_param.param_type);
            let rust_type = map_parameter_to_rust_type(&nested_param.param_type, &nested_param.repeat, &param.name, &def.choices);
            output.push_str(&format!("    pub {}: {},\n", field_name, rust_type));
        }
        
        output.push_str("}\n\n");
        
        // Generate impl
        output.push_str(&format!("impl {} {{\n", struct_name));
        output.push_str(&format!("    pub const TYPE_NUM: u16 = {};\n", type_num));
        output.push_str(&format!("    pub const NAME: &'static str = \"{}\";\n", param.name));
        output.push_str(&format!("    pub const IS_TV_ENCODED: bool = {};\n\n", is_tv));
        
        // Generate byte_length method
        let has_content = !param.fields.is_empty() || !param.parameters.is_empty();
        output.push_str("    pub fn byte_length(&self) -> usize {\n");
        if has_content {
            if is_tv {
                output.push_str("        let mut length = 1; // TV header (1 byte)\n");
            } else {
                output.push_str("        let mut length = 4; // TLV header (4 bytes)\n");
            }
            
            // Group fields for bit packing
            let field_chunks = group_fields_for_packing(&param.fields);
            
            // Add field lengths
            for chunk in &field_chunks {
                match chunk {
                    FieldChunk::Single(field) => {
                        if !field.is_reserved {
                            let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                            output.push_str(&generate_byte_length_field(&field_name, &field.field_type, field.is_reserved, &field.field_type));
                        } else {
                            output.push_str(&generate_byte_length_field("", &field.field_type, field.is_reserved, &field.field_type));
                        }
                    }
                    FieldChunk::BitPacked(group) => {
                        output.push_str(&generate_byte_length_bitgroup(group));
                    }
                }
            }
            
            // Add parameter lengths
            for nested_param in &param.parameters {
                let field_name = to_snake_case(&nested_param.param_type);
                let param_type = to_pascal_case(&nested_param.param_type);
                let rust_type = map_parameter_to_rust_type(&nested_param.param_type, &nested_param.repeat, &param.name, &def.choices);
                let is_llrp_parameter_vec = rust_type == "Vec<LlrpParameter>";
                output.push_str(&generate_byte_length_parameter(&field_name, &param_type, &nested_param.repeat, is_llrp_parameter_vec, &def.choices));
            }
            
            output.push_str("        length\n");
        } else {
            if is_tv {
                output.push_str("        1 // TV header only (1 byte)\n");
            } else {
                output.push_str("        4 // TLV header only (4 bytes)\n");
            }
        }
        output.push_str("    }\n\n");
        
        // Generate encode method
        output.push_str("    pub fn encode<W: Write>(&self, writer: &mut W) -> Result<()> {\n");
        if is_tv {
            // TV encoding: 1-byte header [1-bit flag=1][7-bit type]
            output.push_str("        // Write TV header (1 byte)\n");
            output.push_str(&format!("        let tv_header = 0x80 | (Self::TYPE_NUM & 0x7F); // Bit 0 = 1, 7-bit type\n"));
            output.push_str("        writer.write_u8(tv_header as u8)?;\n");
            output.push_str("        \n");
        } else {
            // TLV encoding: 4-byte header [6-bit reserved=0][10-bit type][16-bit length]
            output.push_str("        // Write TLV header (4 bytes)\n");
            output.push_str(&format!("        let type_header = (Self::TYPE_NUM & 0x03FF) as u16; // 10-bit type\n"));
            output.push_str("        writer.write_u16::<BigEndian>(type_header)?;\n");
            output.push_str("        let length = self.byte_length() as u16;\n");
            output.push_str("        writer.write_u16::<BigEndian>(length)?;\n");
            output.push_str("        \n");
        }
        
        // Group fields for bit packing
        let field_chunks = group_fields_for_packing(&param.fields);
        
        // Encode fields (with bit packing)
        for chunk in &field_chunks {
            match chunk {
                FieldChunk::Single(field) => {
                    if !field.is_reserved {
                        let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                        output.push_str(&generate_encode_field(&field_name, &field.field_type, field.is_reserved, &field.field_type));
                    } else {
                        output.push_str(&generate_encode_field("", &field.field_type, field.is_reserved, &field.field_type));
                    }
                }
                FieldChunk::BitPacked(group) => {
                    output.push_str(&generate_encode_bitgroup(group));
                }
            }
        }
        
        // Encode nested parameters
        for nested_param in &param.parameters {
            let field_name = to_snake_case(&nested_param.param_type);
            let param_type = to_pascal_case(&nested_param.param_type);
            let rust_type = map_parameter_to_rust_type(&nested_param.param_type, &nested_param.repeat, &param.name, &def.choices);
            let is_llrp_parameter_vec = rust_type == "Vec<LlrpParameter>";
            output.push_str(&generate_encode_parameter(&field_name, &param_type, &nested_param.repeat, is_llrp_parameter_vec, &def.choices));
        }
        
        output.push_str("        Ok(())\n");
        output.push_str("    }\n\n");
        
        // Generate decode method
        output.push_str("    #[allow(unused_mut)]\n");
        output.push_str("    pub fn decode<R: Read>(reader: &mut R) -> Result<Self> {\n");
        
        // Check if this parameter has utf8v/bytesToEnd field followed by optional nested parameters
        // If so, use special decode logic with the helper function
        let has_string_field = param.fields.iter().any(|f| f.field_type == "utf8v" || f.field_type == "bytesToEnd");
        let has_optional_params = param.parameters.iter().any(|p| p.repeat == "0-1" || p.repeat == "0-N");
        let needs_special_string_handling = !is_tv && has_string_field && has_optional_params;
        
        if is_tv {
            // TV decoding: Read 1-byte header, decode directly from reader (fixed size)
            output.push_str("        // Read TV header (1 byte)\n");
            output.push_str("        let tv_header = reader.read_u8()?;\n");
            output.push_str("        let is_tv = (tv_header & 0x80) != 0; // Check bit 0\n");
            output.push_str("        if !is_tv {\n");
            output.push_str("            return Err(LlrpError::InvalidData(format!(\"Expected TV-encoded parameter, got TLV\")));\n");
            output.push_str("        }\n");
            output.push_str("        let param_type = (tv_header & 0x7F) as u16; // Extract 7-bit type\n");
            output.push_str(&format!("        if param_type != Self::TYPE_NUM {{\n"));
            output.push_str(&format!("            return Err(LlrpError::InvalidData(format!(\"Expected type {{}}, got {{}}\", Self::TYPE_NUM, param_type)));\n"));
            output.push_str("        }\n");
            output.push_str("        \n");
            output.push_str("        // TV parameters are fixed-size, read directly from reader\n");
        } else {
            // TLV decoding: Read 4-byte header, buffer data, decode from buffer with validation
            output.push_str("        // Read TLV header (4 bytes)\n");
            output.push_str("        let type_header = reader.read_u16::<BigEndian>()?;\n");
            output.push_str("        let is_tv = (type_header & 0x8000) != 0; // Check bit 0 of first byte\n");
            output.push_str("        if is_tv {\n");
            output.push_str("            return Err(LlrpError::InvalidData(format!(\"Expected TLV-encoded parameter, got TV\")));\n");
            output.push_str("        }\n");
            output.push_str("        let param_type = type_header & 0x03FF; // Extract 10-bit type\n");
            output.push_str(&format!("        if param_type != Self::TYPE_NUM {{\n"));
            output.push_str(&format!("            return Err(LlrpError::InvalidData(format!(\"Expected type {{}}, got {{}}\", Self::TYPE_NUM, param_type)));\n"));
            output.push_str("        }\n");
            output.push_str("        let length = reader.read_u16::<BigEndian>()?;\n");
            output.push_str("        let data_length = (length as usize).saturating_sub(4); // Subtract header size\n");
            output.push_str("        \n");
            output.push_str("        // Read parameter data into buffer for TLV validation\n");
            output.push_str("        let mut data = vec![0u8; data_length];\n");
            output.push_str("        reader.read_exact(&mut data)?;\n");
            output.push_str("        let mut data_reader = &data[..];\n");
            if needs_special_string_handling {
                output.push_str("        #[allow(unused_variables)]\n");
            }
            output.push_str("        let data_reader = &mut data_reader; // Make mutable reference for Read trait\n");
            output.push_str("        \n");
        }
        
        // Group fields for bit packing
        let field_chunks = group_fields_for_packing(&param.fields);
        
        // Decode fields (TV uses direct reader, TLV uses buffered data_reader)
        if needs_special_string_handling {
            // Special case: utf8v/bytesToEnd field followed by optional parameters
            // We need to calculate the string length by finding where parameters start
            
            // First, decode all non-string fields
            let mut string_field_name = String::new();
            let mut string_start_offset = 0usize;
            
            for chunk in &field_chunks {
                match chunk {
                    FieldChunk::Single(field) => {
                        if !field.is_reserved && (field.field_type == "utf8v" || field.field_type == "bytesToEnd") {
                            string_field_name = to_snake_case(&field.name);
                            // Don't decode it yet, just track the offset
                            string_start_offset += 0; // Will be calculated from consumed bytes
                            break; // Assume only one string field
                        }
                        
                        if !field.is_reserved {
                            let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                            let decode_code = generate_decode_field(&field_name, &field.field_type, field.is_reserved, &field.field_type);
                            let decode_code = decode_code
                                .replace("reader.read", "data_reader.read")
                                .replace("reader)?", "data_reader)?");
                            output.push_str(&decode_code);
                            
                            // Track offset for string
                            string_start_offset += get_field_byte_size(&field.field_type);
                        } else {
                            let decode_code = generate_decode_field("", &field.field_type, field.is_reserved, &field.field_type);
                            let decode_code = decode_code
                                .replace("reader.read", "data_reader.read")
                                .replace("reader)?", "data_reader)?");
                            output.push_str(&decode_code);
                            string_start_offset += get_field_byte_size(&field.field_type);
                        }
                    }
                    FieldChunk::BitPacked(group) => {
                        let bitgroup_code = generate_decode_bitgroup(group);
                        output.push_str(&bitgroup_code);
                        string_start_offset += group.total_bytes;
                    }
                }
            }
            
            // Use helper to extract string and find parameter start
            output.push_str(&format!("        let ({}, params_start) = crate::read_string_before_params(&data, {})?;\n", 
                string_field_name, string_start_offset));
            output.push_str("        let mut data_reader = &data[params_start..];\n");
            output.push_str("        let data_reader = &mut data_reader;\n");
            
        } else {
            // Normal case: decode fields as usual
            for chunk in &field_chunks {
                match chunk {
                    FieldChunk::Single(field) => {
                        if !field.is_reserved {
                            let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                            let decode_code = generate_decode_field(&field_name, &field.field_type, field.is_reserved, &field.field_type);
                            if !is_tv {
                                // TLV: Use buffered data_reader
                                let decode_code = decode_code
                                    .replace("reader.read", "data_reader.read")
                                    .replace("reader)?", "data_reader)?");
                                output.push_str(&decode_code);
                            } else {
                                // TV: Use direct reader
                                output.push_str(&decode_code);
                            }
                        } else {
                            let decode_code = generate_decode_field("", &field.field_type, field.is_reserved, &field.field_type);
                            if !is_tv {
                                let decode_code = decode_code
                                    .replace("reader.read", "data_reader.read")
                                    .replace("reader)?", "data_reader)?");
                                output.push_str(&decode_code);
                            } else {
                                output.push_str(&decode_code);
                            }
                        }
                    }
                    FieldChunk::BitPacked(group) => {
                        let bitgroup_code = generate_decode_bitgroup(group);
                        if !is_tv {
                            // TLV: Use buffered data_reader
                            output.push_str(&bitgroup_code);
                        } else {
                            // TV: Use direct reader
                            output.push_str(&bitgroup_code);
                        }
                    }
                }
            }
        }
        
        // Decode nested parameters (TV params should not have sub-parameters per spec)
        if !param.parameters.is_empty() {
            if is_tv {
                output.push_str("        // WARNING: TV parameters should not contain sub-parameters per LLRP spec!\n");
            }
            
            // Count optional parameters - if we have multiple, use dynamic dispatch
            let optional_count = param.parameters.iter()
                .filter(|p| p.repeat == "0-1" || p.repeat == "0-N")
                .count();
            
            // Use dynamic dispatch for parameters with multiple optional sub-parameters
            if optional_count > 1 && !is_tv {
                // Decode required parameters (like Timestamp choice) FIRST, before the loop
                for nested_param in &param.parameters {
                    if nested_param.repeat == "1" {
                        let field_name = to_snake_case(&nested_param.param_type);
                        let param_type = to_pascal_case(&nested_param.param_type);
                        output.push_str(&format!("        let {} = {}::decode(data_reader)?;\n", field_name, param_type));
                    }
                }
                
                // Initialize optional fields
                for nested_param in &param.parameters {
                    let field_name = to_snake_case(&nested_param.param_type);
                    match nested_param.repeat.as_str() {
                        "0-1" => {
                            output.push_str(&format!("        let mut {} = None;\n", field_name));
                        }
                        "0-N" | "1-N" => {
                            output.push_str(&format!("        let mut {} = Vec::new();\n", field_name));
                        }
                        _ => {}
                    }
                }
                
                // Dynamic dispatch loop
                output.push_str("        while !data_reader.is_empty() {\n");
                output.push_str("            match crate::decode_next_parameter(data_reader)? {\n");
                
                // Track which concrete types we've already handled to avoid duplicates
                let mut handled_types = Vec::new();
                
                for nested_param in &param.parameters {
                    // Skip required parameters (already decoded before loop)
                    if nested_param.repeat == "1" {
                        continue;
                    }
                    
                    let field_name = to_snake_case(&nested_param.param_type);
                    let param_type = to_pascal_case(&nested_param.param_type);
                    let rust_type = map_parameter_to_rust_type(&nested_param.param_type, &nested_param.repeat, &param.name, &def.choices);
                    let is_boxed = rust_type.contains("Box<");
                    let is_llrp_parameter_vec = rust_type == "Vec<LlrpParameter>";
                    
                    // Resolve choice types to concrete types
                    let concrete_types = resolve_choice_types(&param_type, &def.choices);
                    
                    match nested_param.repeat.as_str() {
                        "0-1" => {
                            for concrete_type in concrete_types {
                                let concrete_pascal = to_pascal_case(concrete_type);
                                // Skip if we've already generated a match arm for this type
                                if handled_types.contains(&concrete_pascal) {
                                    continue;
                                }
                                handled_types.push(concrete_pascal.clone());
                                
                                if is_boxed {
                                    output.push_str(&format!("                LlrpParameter::{}(p) => {} = Some(Box::new(p)),\n", 
                                        concrete_pascal, field_name));
                                } else {
                                    output.push_str(&format!("                LlrpParameter::{}(p) => {} = Some(p),\n", 
                                        concrete_pascal, field_name));
                                }
                            }
                        }
                        "0-N" | "1-N" => {
                            for concrete_type in concrete_types {
                                let concrete_pascal = to_pascal_case(concrete_type);
                                // Skip if we've already generated a match arm for this type
                                if handled_types.contains(&concrete_pascal) {
                                    continue;
                                }
                                handled_types.push(concrete_pascal.clone());
                                
                                if is_llrp_parameter_vec {
                                    // Field is Vec<LlrpParameter>, wrap the parameter
                                    output.push_str(&format!("                LlrpParameter::{}(p) => {}.push(LlrpParameter::{}(p)),\n", 
                                        concrete_pascal, field_name, concrete_pascal));
                                } else {
                                    // Field is Vec<ConcreteType>, push directly
                                    output.push_str(&format!("                LlrpParameter::{}(p) => {}.push(p),\n", 
                                        concrete_pascal, field_name));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                
                output.push_str("                _ => return Err(LlrpError::InvalidData(\n");
                output.push_str(&format!("                    format!(\"Unexpected parameter in {}\")\n", param.name));
                output.push_str("                )),\n");
                output.push_str("            }\n");
                output.push_str("        }\n");
            } else {
                // Use simple sequential decode for parameters with 0-1 optional sub-parameters
                for nested_param in &param.parameters {
                    let field_name = to_snake_case(&nested_param.param_type);
                    let param_type = to_pascal_case(&nested_param.param_type);
                    let rust_type = map_parameter_to_rust_type(&nested_param.param_type, &nested_param.repeat, &param.name, &def.choices);
                    let is_boxed = rust_type.contains("Box<");
                    let is_llrp_parameter_vec = rust_type == "Vec<LlrpParameter>";
                    
                    if is_llrp_parameter_vec && !is_tv {
                        // Special handling for Vec<LlrpParameter> even in sequential decode
                        output.push_str(&format!("        let mut {} = Vec::new();\n", field_name));
                        output.push_str("        while !data_reader.is_empty() {\n");
                        output.push_str("            match crate::decode_next_parameter(data_reader) {\n");
                        output.push_str(&format!("                Ok(param) => {}.push(param),\n", field_name));
                        output.push_str("                Err(_) => break,\n");
                        output.push_str("            }\n");
                        output.push_str("        }\n");
                    } else {
                        let decode_code = generate_decode_parameter(&field_name, &param_type, &nested_param.repeat, is_boxed);
                        if !is_tv {
                            // TLV: Use buffered data_reader
                            let decode_code = decode_code
                                .replace("decode(reader)", "decode(data_reader)")
                                .replace("decode(reader)", "decode(data_reader)");
                            output.push_str(&decode_code);
                        } else {
                            // TV: Use direct reader (should not reach here if spec-compliant)
                            output.push_str(&decode_code);
                        }
                    }
                }
            }
        }
        
        // TLV parameters need data consumption validation; TV parameters don't (fixed size)
        if !is_tv {
            output.push_str("        // Validate all parameter data was consumed\n");
            output.push_str("        if !data_reader.is_empty() {\n");
            output.push_str("            return Err(LlrpError::InvalidData(\n");
            output.push_str(&format!("                format!(\"Parameter {} data not fully consumed: {{}} bytes remaining\", data_reader.len())\n", param.name));
            output.push_str("            ));\n");
            output.push_str("        }\n");
            output.push_str("        \n");
        }
        output.push_str("        Ok(Self {\n");
        for field in &param.fields {
            if !field.is_reserved {
                let field_name = escape_rust_keyword(&to_snake_case(&field.name));
                output.push_str(&format!("            {},\n", field_name));
            }
        }
        for nested_param in &param.parameters {
            let field_name = to_snake_case(&nested_param.param_type);
            output.push_str(&format!("            {},\n", field_name));
        }
        output.push_str("        })\n");
        output.push_str("    }\n");
        
        output.push_str("}\n\n");
    }
    
    // Generate enums
    output.push_str("// ============ ENUMERATIONS ============\n\n");
    for enum_def in &def.enumerations {
        let enum_name = to_pascal_case(&enum_def.name);
        
        // Determine the underlying integer type based on maximum value
        let max_value = enum_def.entries.iter()
            .map(|e| e.value.parse::<u64>().unwrap_or(0))
            .max()
            .unwrap_or(0);
        
        let int_type = if max_value <= u8::MAX as u64 {
            "u8"
        } else if max_value <= u16::MAX as u64 {
            "u16"
        } else {
            "u32"
        };
        
        // Generate enum definition
        output.push_str(&format!(
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum {} {{\n",
            enum_name
        ));
        
        for entry in &enum_def.entries {
            let variant_name = to_pascal_case(&entry.name);
            output.push_str(&format!("    {} = {},\n", variant_name, entry.value));
        }
        
        output.push_str("}\n\n");
        
        // Generate From<EnumType> for int_type (for encoding)
        output.push_str(&format!("impl From<{}> for {} {{\n", enum_name, int_type));
        output.push_str(&format!("    fn from(value: {}) -> Self {{\n", enum_name));
        output.push_str("        value as Self\n");
        output.push_str("    }\n");
        output.push_str("}\n\n");
        
        // Generate TryFrom<int_type> for EnumType (for decoding)
        output.push_str(&format!("impl TryFrom<{}> for {} {{\n", int_type, enum_name));
        output.push_str("    type Error = LlrpError;\n\n");
        output.push_str(&format!("    fn try_from(value: {}) -> Result<Self> {{\n", int_type));
        output.push_str("        match value {\n");
        for entry in &enum_def.entries {
            let variant_name = to_pascal_case(&entry.name);
            output.push_str(&format!("            {} => Ok({}::{}),\n", entry.value, enum_name, variant_name));
        }
        output.push_str(&format!("            _ => Err(LlrpError::InvalidData(format!(\"Invalid {} value: {{}}\", value))),\n", enum_name));
        output.push_str("        }\n");
        output.push_str("    }\n");
        output.push_str("}\n\n");
    }
    
    // Generate choice type aliases
    output.push_str("// ============ CHOICES (Type Aliases) ============\n\n");
    for choice in &def.choices {
        let choice_name = to_pascal_case(&choice.name);
        
        // Use the first option as the concrete type (most choices only have one)
        if let Some(first_option) = choice.options.first() {
            let concrete_type = to_pascal_case(first_option);
            output.push_str(&format!("pub type {} = {};\n", choice_name, concrete_type));
        }
    }
    output.push_str("\n");
    
    // ============ TYPE REGISTRY ============
    output.push_str("// ============ TYPE REGISTRY ============\n\n");
    
    // Generate LlrpParameter enum wrapping all parameter types
    output.push_str("/// Enum wrapper for all LLRP parameter types\n");
    output.push_str("/// Enables dynamic parameter decoding based on type number\n");
    output.push_str("#[derive(Debug, Clone)]\n");
    output.push_str("pub enum LlrpParameter {\n");
    for param in &def.parameters {
        let name = to_pascal_case(&param.name);
        output.push_str(&format!("    {}({}),\n", name, name));
    }
    output.push_str("}\n\n");
    
    // Generate impl for LlrpParameter with helper methods
    output.push_str("impl LlrpParameter {\n");
    output.push_str("    /// Get the type number for this parameter\n");
    output.push_str("    pub fn type_num(&self) -> u16 {\n");
    output.push_str("        match self {\n");
    for param in &def.parameters {
        let name = to_pascal_case(&param.name);
        output.push_str(&format!("            LlrpParameter::{}(_) => {}::TYPE_NUM,\n", name, name));
    }
    output.push_str("        }\n");
    output.push_str("    }\n\n");
    
    output.push_str("    /// Get the name for this parameter\n");
    output.push_str("    pub fn name(&self) -> &'static str {\n");
    output.push_str("        match self {\n");
    for param in &def.parameters {
        let name = to_pascal_case(&param.name);
        output.push_str(&format!("            LlrpParameter::{}(_) => {}::NAME,\n", name, name));
    }
    output.push_str("        }\n");
    output.push_str("    }\n\n");
    
    output.push_str("    /// Encode this parameter to a writer\n");
    output.push_str("    pub fn encode<W: Write>(&self, writer: &mut W) -> Result<()> {\n");
    output.push_str("        match self {\n");
    for param in &def.parameters {
        let name = to_pascal_case(&param.name);
        output.push_str(&format!("            LlrpParameter::{}(p) => p.encode(writer),\n", name));
    }
    output.push_str("        }\n");
    output.push_str("    }\n\n");
    
    output.push_str("    /// Calculate byte length of this parameter\n");
    output.push_str("    pub fn byte_length(&self) -> usize {\n");
    output.push_str("        match self {\n");
    for param in &def.parameters {
        let name = to_pascal_case(&param.name);
        output.push_str(&format!("            LlrpParameter::{}(p) => p.byte_length(),\n", name));
    }
    output.push_str("        }\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    
    // Generate decode_parameter dispatch function
    output.push_str("/// Decode a parameter by type number\n");
    output.push_str("/// \n");
    output.push_str("/// This function provides dynamic dispatch for parameter decoding.\n");
    output.push_str("/// It reads the parameter from the reader based on the type number.\n");
    output.push_str("/// \n");
    output.push_str("/// # Arguments\n");
    output.push_str("/// * `reader` - The reader to decode from\n");
    output.push_str("/// * `type_num` - The LLRP parameter type number (1-2047)\n");
    output.push_str("/// \n");
    output.push_str("/// # Returns\n");
    output.push_str("/// * `Ok(LlrpParameter)` - Successfully decoded parameter\n");
    output.push_str("/// * `Err(LlrpError::UnknownParameterType)` - Unknown type number\n");
    output.push_str("pub fn decode_parameter<R: Read>(reader: &mut R, type_num: u16) -> Result<LlrpParameter> {\n");
    output.push_str("    match type_num {\n");
    for param in &def.parameters {
        let name = to_pascal_case(&param.name);
        let type_num = param.type_num.parse::<u16>().unwrap_or(0);
        output.push_str(&format!("        {} => Ok(LlrpParameter::{}({}::decode(reader)?)),\n", 
                                 type_num, name, name));
    }
    output.push_str("        _ => Err(LlrpError::UnknownParameterType(type_num)),\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    
    // Generate TV parameter size lookup
    output.push_str("/// Get the fixed data size (excluding header) for a TV parameter\n");
    output.push_str("/// \n");
    output.push_str("/// TV parameters have a 1-byte header and fixed-size data.\n");
    output.push_str("/// This function returns the data size for known TV parameter types.\n");
    output.push_str("/// \n");
    output.push_str("/// # Returns\n");
    output.push_str("/// * `Some(size)` - Data size in bytes for this TV parameter type\n");
    output.push_str("/// * `None` - Unknown type or not a TV parameter\n");
    output.push_str("fn get_tv_param_data_size(type_num: u16) -> Option<usize> {\n");
    output.push_str("    match type_num {\n");
    // Add all TV parameters (type 1-127) with their data sizes calculated from fields
    for param in &def.parameters {
        let type_num = param.type_num.parse::<u16>().unwrap_or(0);
        if type_num >= 1 && type_num <= 127 {
            // Calculate data size from field definitions
            let mut data_size = 0usize;
            let field_chunks = group_fields_for_packing(&param.fields);
            for chunk in &field_chunks {
                match chunk {
                    FieldChunk::Single(field) => {
                        // Get byte size of this field
                        let bits = field.bit_count;
                        data_size += (bits + 7) / 8; // Round up to nearest byte
                    }
                    FieldChunk::BitPacked(group) => {
                        // Bit group size in bytes
                        data_size += (group.total_bits + 7) / 8;
                    }
                }
            }
            output.push_str(&format!("        {} => Some({}), // {}\n", 
                                     type_num, data_size, param.name));
        }
    }
    output.push_str("        _ => None,\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    
    // Generate decode_next_parameter helper - reads header, determines size, and decodes
    output.push_str("/// Peek at the next parameter type and decode it\n");
    output.push_str("/// \n");
    output.push_str("/// This function reads the parameter header to determine the type and size,\n");
    output.push_str("/// then reads exactly that many bytes and decodes the parameter.\n");
    output.push_str("/// It handles both TV (1-byte) and TLV (4-byte) parameter headers.\n");
    output.push_str("/// \n");
    output.push_str("/// For TV parameters: Header indicates type, lookup fixed size\n");
    output.push_str("/// For TLV parameters: Header includes length field\n");
    output.push_str("/// \n");
    output.push_str("/// # Arguments\n");
    output.push_str("/// * `reader` - The reader to decode from\n");
    output.push_str("/// \n");
    output.push_str("/// # Returns\n");
    output.push_str("/// * `Ok(LlrpParameter)` - Successfully decoded parameter\n");
    output.push_str("/// * `Err` - I/O error or unknown parameter type\n");
    output.push_str("pub fn decode_next_parameter<R: Read>(reader: &mut R) -> Result<LlrpParameter> {\n");
    output.push_str("    // Peek at first byte to determine TV vs TLV\n");
    output.push_str("    let first_byte = reader.read_u8()?;\n");
    output.push_str("    let is_tv = (first_byte & 0x80) != 0;\n");
    output.push_str("    \n");
    output.push_str("    if is_tv {\n");
    output.push_str("        // TV parameter: 7-bit type, no length field\n");
    output.push_str("        let type_num = (first_byte & 0x7F) as u16;\n");
    output.push_str("        \n");
    output.push_str("        // Look up the fixed data size for this TV parameter\n");
    output.push_str("        let data_size = get_tv_param_data_size(type_num)\n");
    output.push_str("            .ok_or_else(|| LlrpError::UnknownParameterType(type_num))?;\n");
    output.push_str("        \n");
    output.push_str("        // Read exactly data_size bytes\n");
    output.push_str("        let mut data = vec![0u8; data_size];\n");
    output.push_str("        reader.read_exact(&mut data)?;\n");
    output.push_str("        \n");
    output.push_str("        // Build complete parameter buffer (header + data)\n");
    output.push_str("        let mut buffer = Vec::with_capacity(1 + data_size);\n");
    output.push_str("        buffer.push(first_byte);\n");
    output.push_str("        buffer.extend_from_slice(&data);\n");
    output.push_str("        \n");
    output.push_str("        let mut cursor = &buffer[..];\n");
    output.push_str("        decode_parameter(&mut cursor, type_num)\n");
    output.push_str("    } else {\n");
    output.push_str("        // TLV parameter: read full 4-byte header to get length\n");
    output.push_str("        let second_byte = reader.read_u8()?;\n");
    output.push_str("        let type_num = (u16::from_be_bytes([first_byte, second_byte])) & 0x03FF;\n");
    output.push_str("        let length = reader.read_u16::<BigEndian>()?;\n");
    output.push_str("        \n");
    output.push_str("        // Length includes the 4-byte header, so subtract it to get data size\n");
    output.push_str("        let data_size = (length as usize).saturating_sub(4);\n");
    output.push_str("        \n");
    output.push_str("        // Read exactly data_size bytes\n");
    output.push_str("        let mut data = vec![0u8; data_size];\n");
    output.push_str("        reader.read_exact(&mut data)?;\n");
    output.push_str("        \n");
    output.push_str("        // Build complete parameter buffer (header + data)\n");
    output.push_str("        let mut buffer = Vec::with_capacity(4 + data_size);\n");
    output.push_str("        buffer.push(first_byte);\n");
    output.push_str("        buffer.push(second_byte);\n");
    output.push_str("        buffer.write_u16::<BigEndian>(length)?;\n");
    output.push_str("        buffer.extend_from_slice(&data);\n");
    output.push_str("        \n");
    output.push_str("        let mut cursor = &buffer[..];\n");
    output.push_str("        decode_parameter(&mut cursor, type_num)\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    
    // ============ MESSAGE ENUM ============
    output.push_str("// ============ MESSAGE ENUM ============\n\n");
    
    output.push_str("/// Enum wrapper for all LLRP message types\n");
    output.push_str("/// Enables dynamic message decoding based on type number\n");
    output.push_str("#[derive(Debug, Clone)]\n");
    output.push_str("pub enum LlrpMessage {\n");
    for msg in &def.messages {
        let name = to_pascal_case(&msg.name);
        output.push_str(&format!("    {}({}),\n", name, name));
    }
    output.push_str("}\n\n");
    
    // Generate decode method
    output.push_str("impl LlrpMessage {\n");
    output.push_str("    /// Decode a message by reading and dispatching on type number\n");
    output.push_str("    pub fn decode<R: Read>(reader: &mut R) -> Result<(Self, u32)> {\n");
    output.push_str("        // Read 10-byte header to get type\n");
    output.push_str("        let mut header = [0u8; 10];\n");
    output.push_str("        reader.read_exact(&mut header)?;\n");
    output.push_str("        \n");
    output.push_str("        let type_num = (u16::from_be_bytes([header[0], header[1]])) & 0x03FF;\n");
    output.push_str("        \n");
    output.push_str("        // Rebuild reader with header included\n");
    output.push_str("        let length = u32::from_be_bytes([header[2], header[3], header[4], header[5]]);\n");
    output.push_str("        let data_len = (length as usize).saturating_sub(10);\n");
    output.push_str("        let mut data = vec![0u8; data_len];\n");
    output.push_str("        reader.read_exact(&mut data)?;\n");
    output.push_str("        \n");
    output.push_str("        let mut buffer = Vec::with_capacity(length as usize);\n");
    output.push_str("        buffer.extend_from_slice(&header);\n");
    output.push_str("        buffer.extend_from_slice(&data);\n");
    output.push_str("        let mut cursor = &buffer[..];\n");
    output.push_str("        \n");
    output.push_str("        match type_num {\n");
    for msg in &def.messages {
        let name = to_pascal_case(&msg.name);
        let type_num = msg.type_num.parse::<u16>().unwrap_or(0);
        output.push_str(&format!(
            "            {} => {{ let (m, id) = {}::decode(&mut cursor)?; Ok((LlrpMessage::{}(m), id)) }},\n",
            type_num, name, name
        ));
    }
    output.push_str("            _ => Err(LlrpError::InvalidData(format!(\"Unknown message type: {}\", type_num))),\n");
    output.push_str("        }\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    
    output
}

fn map_parameter_to_rust_type(param_type: &str, repeat: &str, parent_name: &str, choices: &[ChoiceDef]) -> String {
    let base_type = to_pascal_case(param_type);
    let parent_type = to_pascal_case(parent_name);
    
    // Check if this is a choice type with multiple concrete options
    let is_multi_choice = resolve_choice_types(&base_type, choices).len() > 1;
    
    // Check for self-reference - box it to break recursion
    let is_self_ref = base_type == parent_type;
    
    match repeat {
        "1" => {
            if is_self_ref {
                format!("Box<{}>", base_type)
            } else {
                base_type
            }
        }
        "0-1" => {
            if is_self_ref {
                format!("Option<Box<{}>>", base_type)
            } else {
                format!("Option<{}>", base_type)
            }
        }
        "0-N" | "1-N" => {
            // Use LlrpParameter for choice types with multiple options
            if is_multi_choice {
                "Vec<LlrpParameter>".to_string()
            } else {
                format!("Vec<{}>", base_type)
            }
        }
        _ => base_type,
    }
}

/// Enum to represent either a single byte-aligned field or a group of bit-packed fields
#[derive(Debug, Clone)]
enum FieldChunk {
    Single(FieldDef),
    BitPacked(BitGroup),
}

/// Analyze fields and group consecutive sub-byte fields for bit packing
fn group_fields_for_packing(fields: &[FieldDef]) -> Vec<FieldChunk> {
    let mut chunks = Vec::new();
    let mut i = 0;
    
    while i < fields.len() {
        let field = &fields[i];
        
        // Check if this field needs bit packing (< 8 bits)
        if field.bit_count > 0 && field.bit_count < 8 {
            // Start a bit group
            let mut group_fields = vec![field.clone()];
            let mut total_bits = field.bit_count;
            i += 1;
            
            // Collect consecutive sub-byte fields (max 32 bits / 4 bytes)
            // Continue while total would fit in 32 bits AND we're not byte-aligned yet
            while i < fields.len() && total_bits < 32 {
                let next_field = &fields[i];
                // Include field if it's sub-byte OR if we're mid-byte and need to complete it
                let would_fit = total_bits + next_field.bit_count <= 32;
                let is_continuing_group = (total_bits % 8) != 0; // Mid-byte, must continue
                
                if would_fit && (next_field.bit_count < 8 || is_continuing_group || next_field.is_reserved) {
                    total_bits += next_field.bit_count;
                    group_fields.push(next_field.clone());
                    i += 1;
                    
                    // Stop if we've reached byte alignment (unless next is also sub-byte)
                    if (total_bits % 8) == 0 && i < fields.len() {
                        let peek_next = &fields[i];
                        if peek_next.bit_count >= 8 && !peek_next.is_reserved {
                            break;
                        }
                    }
                } else {
                    break;
                }
            }
            
            let total_bytes = (total_bits + 7) / 8; // Round up
            chunks.push(FieldChunk::BitPacked(BitGroup {
                fields: group_fields,
                total_bits,
                total_bytes,
            }));
        } else {
            // Single byte-aligned field or variable-length field
            chunks.push(FieldChunk::Single(field.clone()));
            i += 1;
        }
    }
    
    chunks
}

/// Get the number of bits for an LLRP field type
fn get_bit_count(llrp_type: &str) -> usize {
    match llrp_type {
        "u1" => 1,
        "u2" => 2,
        "u8" | "s8" => 8,
        "u16" | "s16" => 16,
        "u32" | "s32" => 32,
        "u64" | "s64" => 64,
        "u96" => 96,
        "utf8v" | "bytesToEnd" | "u1v" | "u8v" | "u16v" | "u32v" | "u64v" | 
        "s8v" | "s16v" | "s32v" | "s64v" => 0, // Variable length
        _ => 0,
    }
}

/// Get the byte size of a fixed-size field type
fn get_field_byte_size(llrp_type: &str) -> usize {
    match llrp_type {
        "u1" | "u2" | "u8" | "s8" => 1,
        "u16" | "s16" => 2,
        "u32" | "s32" => 4,
        "u64" | "s64" => 8,
        "u96" => 12,
        _ => 0, // Variable or unknown
    }
}

/// Determine if a parameter uses TV (Type-Value) encoding based on type number.
/// Per LLRP 1.1 spec section 17.2.1:
/// - TV parameters: Type 1-127, use 1-byte header with bit 0 = 1, NO length field
/// - TLV parameters: Type 128-2047, use 4-byte header with bit 0 = 0, WITH length field
fn is_tv_parameter(type_num: u16) -> bool {
    type_num >= 1 && type_num <= 127
}

fn map_llrp_type_to_rust(llrp_type: &str) -> String {
    match llrp_type {
        "u1" => "bool".to_string(),
        "u2" => "u8".to_string(),
        "u8" => "u8".to_string(),
        "s8" => "i8".to_string(),
        "u16" => "u16".to_string(),
        "s16" => "i16".to_string(),
        "u32" => "u32".to_string(),
        "s32" => "i32".to_string(),
        "u64" => "u64".to_string(),
        "s64" => "i64".to_string(),
        "u96" => "[u8; 12]".to_string(),
        "utf8v" => "String".to_string(),
        "bytesToEnd" => "Vec<u8>".to_string(),
        "u1v" => "Vec<u8>".to_string(),  // Bit vector, store as bytes
        "u8v" => "Vec<u8>".to_string(),
        "u16v" => "Vec<u16>".to_string(),
        "u32v" => "Vec<u32>".to_string(),
        "u64v" => "Vec<u64>".to_string(),
        "s8v" => "Vec<i8>".to_string(),
        "s16v" => "Vec<i16>".to_string(),
        "s32v" => "Vec<i32>".to_string(),
        "s64v" => "Vec<i64>".to_string(),
        _ => "Vec<u8>".to_string(),  // Default to Vec<u8> for unknown types
    }
}

fn to_pascal_case(s: &str) -> String {
    s.split('_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
                }
            }
        })
        .collect()
}

fn to_snake_case(s: &str) -> String {
    let mut result = String::new();
    let chars: Vec<char> = s.chars().collect();
    
    for i in 0..chars.len() {
        let ch = chars[i];
        
        if ch.is_uppercase() {
            let is_start = i == 0;
            let prev_is_lower = i > 0 && chars[i - 1].is_lowercase();
            let prev_is_upper = i > 0 && chars[i - 1].is_uppercase();
            let next_is_lower = i + 1 < chars.len() && chars[i + 1].is_lowercase();
            
            // Add underscore if:
            // 1. Previous char was lowercase (camelCase boundary: "fooBar" -> "foo_bar")
            // 2. We're in an acronym and next is lowercase (acronym end: "HTTPServer" -> "http_server")
            let needs_underscore = !is_start && (prev_is_lower || (prev_is_upper && next_is_lower));
            
            if needs_underscore {
                result.push('_');
            }
            
            result.push(ch.to_lowercase().next().unwrap());
        } else {
            result.push(ch);
        }
    }
    
    result
}

fn escape_rust_keyword(s: &str) -> String {
    // List of Rust keywords that need to be escaped
    match s {
        "as" | "break" | "const" | "continue" | "crate" | "else" | "enum" |
        "extern" | "false" | "fn" | "for" | "if" | "impl" | "in" | "let" |
        "loop" | "match" | "mod" | "move" | "mut" | "pub" | "ref" | "return" |
        "self" | "Self" | "static" | "struct" | "super" | "trait" | "true" |
        "type" | "unsafe" | "use" | "where" | "while" | "async" | "await" |
        "dyn" | "abstract" | "become" | "box" | "do" | "final" | "macro" |
        "override" | "priv" | "typeof" | "unsized" | "virtual" | "yield" => {
            format!("r#{}", s)
        }
        _ => s.to_string()
    }
}

fn generate_encode_field(field_name: &str, field_type: &str, is_reserved: bool, bit_count: &str) -> String {
    if is_reserved {
        // Reserved fields: write zeros
        let bits: usize = bit_count.parse().unwrap_or(0);
        let bytes = (bits + 7) / 8;
        if bytes == 1 {
            return "        writer.write_u8(0)?; // reserved\n".to_string();
        } else if bytes == 2 {
            return "        writer.write_u16::<BigEndian>(0)?; // reserved\n".to_string();
        } else if bytes == 4 {
            return "        writer.write_u32::<BigEndian>(0)?; // reserved\n".to_string();
        } else {
            return format!("        writer.write_all(&[0u8; {}])?; // reserved {} bits\n", bytes, bits);
        }
    }
    
    match field_type {
        "u8" => format!("        writer.write_u8(self.{})?;\n", field_name),
        "u16" => format!("        writer.write_u16::<BigEndian>(self.{})?;\n", field_name),
        "u32" => format!("        writer.write_u32::<BigEndian>(self.{})?;\n", field_name),
        "u64" => format!("        writer.write_u64::<BigEndian>(self.{})?;\n", field_name),
        "u96" => format!("        writer.write_all(&self.{})?;\n", field_name),
        "s8" | "i8" => format!("        writer.write_i8(self.{})?;\n", field_name),
        "s16" | "i16" => format!("        writer.write_i16::<BigEndian>(self.{})?;\n", field_name),
        "s32" | "i32" => format!("        writer.write_i32::<BigEndian>(self.{})?;\n", field_name),
        "s64" | "i64" => format!("        writer.write_i64::<BigEndian>(self.{})?;\n", field_name),
        "u1" => format!("        writer.write_u8(if self.{} {{ 1 }} else {{ 0 }})?;\n", field_name),
        "u2" => format!("        writer.write_u8(self.{})?;\n", field_name),
        "bytesToEnd" | "u1v" | "u8v" => format!("        writer.write_all(&self.{})?;\n", field_name),
        "u16v" => format!("        for val in &self.{} {{\n            writer.write_u16::<BigEndian>(*val)?;\n        }}\n", field_name),
        "u32v" => format!("        for val in &self.{} {{\n            writer.write_u32::<BigEndian>(*val)?;\n        }}\n", field_name),
        "utf8v" => format!("        writer.write_all(self.{}.as_bytes())?;\n", field_name),
        _ => format!("        // TODO: encode {} (type: {})\n", field_name, field_type),
    }
}

fn generate_decode_field(field_name: &str, field_type: &str, is_reserved: bool, bit_count: &str) -> String {
    if is_reserved {
        // Reserved fields: skip bytes
        let bits: usize = bit_count.parse().unwrap_or(0);
        let bytes = (bits + 7) / 8;
        if bytes == 1 {
            return "        let _ = reader.read_u8()?; // skip reserved\n".to_string();
        } else if bytes == 2 {
            return "        let _ = reader.read_u16::<BigEndian>()?; // skip reserved\n".to_string();
        } else if bytes == 4 {
            return "        let _ = reader.read_u32::<BigEndian>()?; // skip reserved\n".to_string();
        } else {
            return format!("        {{\n            let mut reserved = [0u8; {}];\n            reader.read_exact(&mut reserved)?; // skip reserved {} bits\n        }}\n", bytes, bits);
        }
    }
    
    match field_type {
        "u8" => format!("        let {} = reader.read_u8()?;\n", field_name),
        "u16" => format!("        let {} = reader.read_u16::<BigEndian>()?;\n", field_name),
        "u32" => format!("        let {} = reader.read_u32::<BigEndian>()?;\n", field_name),
        "u64" => format!("        let {} = reader.read_u64::<BigEndian>()?;\n", field_name),
        "u96" => {
            format!(
                "        let mut {} = [0u8; 12];\n        reader.read_exact(&mut {})?;\n",
                field_name, field_name
            )
        }
        "s8" | "i8" => format!("        let {} = reader.read_i8()?;\n", field_name),
        "s16" | "i16" => format!("        let {} = reader.read_i16::<BigEndian>()?;\n", field_name),
        "s32" | "i32" => format!("        let {} = reader.read_i32::<BigEndian>()?;\n", field_name),
        "s64" | "i64" => format!("        let {} = reader.read_i64::<BigEndian>()?;\n", field_name),
        "u1" => format!("        let {} = reader.read_u8()? != 0;\n", field_name),
        "u2" => format!("        let {} = reader.read_u8()?;\n", field_name),
        "bytesToEnd" => {
            format!(
                "        let mut {} = Vec::new();\n        reader.read_to_end(&mut {})?;\n",
                field_name, field_name
            )
        }
        "u8v" | "u1v" => {
            // For now, read remaining bytes - proper implementation would need length prefix
            format!(
                "        let mut {} = Vec::new();\n        reader.read_to_end(&mut {})?;\n",
                field_name, field_name
            )
        }
        "u16v" => {
            format!(
                "        let mut {} = Vec::new();\n        while let Ok(val) = reader.read_u16::<BigEndian>() {{\n            {}.push(val);\n        }}\n",
                field_name, field_name
            )
        }
        "u32v" => {
            format!(
                "        let mut {} = Vec::new();\n        while let Ok(val) = reader.read_u32::<BigEndian>() {{\n            {}.push(val);\n        }}\n",
                field_name, field_name
            )
        }
        "utf8v" => {
            format!(
                "        let mut buf = Vec::new();\n        reader.read_to_end(&mut buf)?;\n        let {} = String::from_utf8(buf).map_err(|_| LlrpError::InvalidData(\"Invalid UTF-8\".to_string()))?;\n",
                field_name
            )
        }
        _ => format!("        let {} = Vec::new(); // TODO: decode type {}\n", field_name, field_type),
    }
}

fn generate_encode_parameter(field_name: &str, param_type: &str, repeat: &str, is_llrp_parameter_vec: bool, choices: &[ChoiceDef]) -> String {
    match repeat {
        "1" => {
            // Required parameter - just encode it
            // Note: if it's Box<T>, the encode() call still works (Deref trait)
            format!("        self.{}.encode(writer)?;\n", field_name)
        }
        "0-1" => {
            // Optional parameter (Option<T> or Option<Box<T>>)
            format!(
                "        if let Some(ref param) = self.{} {{\n            param.encode(writer)?;\n        }}\n",
                field_name
            )
        }
        "0-N" | "1-N" => {
            if is_llrp_parameter_vec {
                // Vec<LlrpParameter> - dynamically generate match arms based on choice type
                let concrete_types = resolve_choice_types(param_type, choices);
                
                let mut match_arms = String::new();
                let mut handled = Vec::new();
                
                for concrete_type in concrete_types {
                    let concrete_pascal = to_pascal_case(concrete_type);
                    
                    // Avoid duplicates (e.g., Custom appearing in multiple choices)
                    if handled.contains(&concrete_pascal) {
                        continue;
                    }
                    handled.push(concrete_pascal.clone());
                    
                    match_arms.push_str(&format!(
                        "                LlrpParameter::{}(p) => p.encode(writer)?,\n",
                        concrete_pascal
                    ));
                }
                
                format!(
                    "        for param in &self.{} {{\n            match param {{\n{}                _ => return Err(LlrpError::InvalidData(\"Invalid parameter type for choice {}\".to_string())),\n            }}\n        }}\n",
                    field_name,
                    match_arms,
                    param_type
                )
            } else {
                // Vec<ConcreteType> - encode directly
                format!(
                    "        for param in &self.{} {{\n            param.encode(writer)?;\n        }}\n",
                    field_name
                )
            }
        }
        _ => {
            format!("        // TODO: encode parameter {} with repeat {}\n", field_name, repeat)
        }
    }
}

/// Helper to get all concrete types for a choice, or the type itself if not a choice
fn resolve_choice_types<'a>(param_type: &'a str, choices: &'a [ChoiceDef]) -> Vec<&'a str> {
    // Check if this type is a choice
    for choice in choices {
        let choice_name = to_pascal_case(&choice.name);
        if choice_name == param_type {
            // It's a choice - return all concrete types
            return choice.options.iter().map(|s| s.as_str()).collect();
        }
    }
    // Not a choice - return the type itself
    vec![param_type]
}

fn generate_decode_parameter(field_name: &str, param_type: &str, repeat: &str, is_boxed: bool) -> String {
    match repeat {
        "1" => {
            // Required parameter - decode it or fail
            if is_boxed {
                format!(
                    "        let {} = Box::new({}::decode(reader)?);\n",
                    field_name, param_type
                )
            } else {
                format!(
                    "        let {} = {}::decode(reader)?;\n",
                    field_name, param_type
                )
            }
        }
        "0-1" => {
            // Optional parameter - try to decode, return None if it fails/EOF
            if is_boxed {
                format!(
                    "        let {} = match {}::decode(reader) {{\n            Ok(val) => Some(Box::new(val)),\n            Err(_) => None,\n        }};\n",
                    field_name, param_type
                )
            } else {
                format!(
                    "        let {} = {}::decode(reader).ok();\n",
                    field_name, param_type
                )
            }
        }
        "0-N" | "1-N" => {
            // Vec of parameters - decode until EOF/error
            format!(
                "        let mut {} = Vec::new();\n        while let Ok(item) = {}::decode(reader) {{\n            {}.push(item);\n        }}\n",
                field_name, param_type, field_name
            )
        }
        _ => {
            format!("        let {} = todo!(\"decode parameter with repeat: {}\");\n", field_name, repeat)
        }
    }
}

/// Generate encode code for a bit-packed group
fn generate_encode_bitgroup(group: &BitGroup) -> String {
    let mut code = String::new();
    
    code.push_str("        let mut bits = crate::bitpack::BitWriter::new();\n");
    
    for field in &group.fields {
        if field.is_reserved {
            code.push_str(&format!("        bits.write_reserved({});\n", field.bit_count));
        } else {
            let field_name = escape_rust_keyword(&to_snake_case(&field.name));
            match field.field_type.as_str() {
                "u1" => {
                    code.push_str(&format!("        bits.write_bit(self.{});\n", field_name));
                }
                "u2" => {
                    code.push_str(&format!("        bits.write_bits(self.{}, 2);\n", field_name));
                }
                "u8" if field.bit_count == 8 => {
                    code.push_str(&format!("        bits.write_bits(self.{}, 8);\n", field_name));
                }
                _ => {}
            }
        }
    }
    
    // Determine flush method based on total bytes
    match group.total_bytes {
        1 => code.push_str("        bits.flush_u8(writer)?;\n"),
        2 => code.push_str("        bits.flush_u16(writer)?;\n"),
        3..=4 => code.push_str("        bits.flush_u32(writer)?;\n"),
        _ => panic!("BitGroup too large: {} bytes", group.total_bytes),
    }
    
    code
}

/// Generate decode code for a bit-packed group
fn generate_decode_bitgroup(group: &BitGroup) -> String {
    let mut code = String::new();
    
    // Read based on total bytes
    match group.total_bytes {
        1 => code.push_str("        let mut bits = crate::bitpack::BitReader::read_u8(data_reader)?;\n"),
        2 => code.push_str("        let mut bits = crate::bitpack::BitReader::read_u16(data_reader)?;\n"),
        3..=4 => code.push_str("        let mut bits = crate::bitpack::BitReader::read_u32(data_reader)?;\n"),
        _ => panic!("BitGroup too large: {} bytes", group.total_bytes),
    }
    
    for field in &group.fields {
        if field.is_reserved {
            code.push_str(&format!("        bits.skip_reserved({})?;\n", field.bit_count));
        } else {
            let field_name = escape_rust_keyword(&to_snake_case(&field.name));
            match field.field_type.as_str() {
                "u1" => {
                    code.push_str(&format!("        let {} = bits.read_bit()?;\n", field_name));
                }
                "u2" => {
                    code.push_str(&format!("        let {} = bits.read_bits(2)?;\n", field_name));
                }
                "u8" if field.bit_count == 8 => {
                    code.push_str(&format!("        let {} = bits.read_bits(8)?;\n", field_name));
                }
                _ => {}
            }
        }
    }
    
    code
}

/// Calculate byte length for a bit-packed group
fn generate_byte_length_bitgroup(group: &BitGroup) -> String {
    format!("        length += {}; // {} bits packed\n", group.total_bytes, group.total_bits)
}

fn generate_byte_length_field(field_name: &str, field_type: &str, is_reserved: bool, bit_count: &str) -> String {
    if is_reserved {
        // Reserved fields: calculate byte length from bit count
        let bits: usize = bit_count.parse().unwrap_or(0);
        let bytes = (bits + 7) / 8; // Round up to nearest byte
        return format!("        length += {}; // reserved {} bits\n", bytes, bits);
    }
    
    match field_type {
        "u8" | "s8" | "i8" | "u1" | "u2" => {
            "        length += 1;\n".to_string()
        }
        "u16" | "s16" | "i16" => {
            "        length += 2;\n".to_string()
        }
        "u32" | "s32" | "i32" => {
            "        length += 4;\n".to_string()
        }
        "u64" | "s64" | "i64" => {
            "        length += 8;\n".to_string()
        }
        "u96" => {
            "        length += 12;\n".to_string()
        }
        "bytesToEnd" | "u8v" | "u1v" => {
            format!("        length += self.{}.len();\n", field_name)
        }
        "u16v" => {
            format!("        length += self.{}.len() * 2;\n", field_name)
        }
        "u32v" => {
            format!("        length += self.{}.len() * 4;\n", field_name)
        }
        "u64v" => {
            format!("        length += self.{}.len() * 8;\n", field_name)
        }
        "s8v" => {
            format!("        length += self.{}.len();\n", field_name)
        }
        "s16v" => {
            format!("        length += self.{}.len() * 2;\n", field_name)
        }
        "s32v" => {
            format!("        length += self.{}.len() * 4;\n", field_name)
        }
        "s64v" => {
            format!("        length += self.{}.len() * 8;\n", field_name)
        }
        "utf8v" => {
            format!("        length += self.{}.len();\n", field_name)
        }
        _ => {
            format!("        // TODO: byte_length for field {} (type: {})\n", field_name, field_type)
        }
    }
}

fn generate_byte_length_parameter(field_name: &str, param_type: &str, repeat: &str, is_llrp_parameter_vec: bool, choices: &[ChoiceDef]) -> String {
    match repeat {
        "1" => {
            // Required parameter (or Box<T>) - always add its length
            format!("        length += self.{}.byte_length();\n", field_name)
        }
        "0-1" => {
            // Optional parameter (Option<T> or Option<Box<T>>)
            format!(
                "        if let Some(ref param) = self.{} {{\n            length += param.byte_length();\n        }}\n",
                field_name
            )
        }
        "0-N" | "1-N" => {
            if is_llrp_parameter_vec {
                // Vec<LlrpParameter> - dynamically generate match arms based on choice type
                let concrete_types = resolve_choice_types(param_type, choices);
                
                let mut match_arms = String::new();
                let mut handled = Vec::new();
                
                for concrete_type in concrete_types {
                    let concrete_pascal = to_pascal_case(concrete_type);
                    
                    // Avoid duplicates
                    if handled.contains(&concrete_pascal) {
                        continue;
                    }
                    handled.push(concrete_pascal.clone());
                    
                    match_arms.push_str(&format!(
                        "                LlrpParameter::{}(p) => p.byte_length(),\n",
                        concrete_pascal
                    ));
                }
                
                format!(
                    "        for param in &self.{} {{\n            length += match param {{\n{}                _ => 0,\n            }};\n        }}\n",
                    field_name,
                    match_arms
                )
            } else {
                // Vec of concrete type
                format!(
                    "        length += self.{}.iter().map(|p| p.byte_length()).sum::<usize>();\n",
                    field_name
                )
            }
        }
        _ => {
            format!("        // TODO: byte_length for parameter {} with repeat {}\n", field_name, repeat)
        }
    }
}

fn generate_decode_helpers(def: &LlrpDef) -> String {
    let mut output = String::new();
    
    // Header
    output.push_str("// ============================================================================\n");
    output.push_str("// AUTO-GENERATED by build.rs from llrp-1x0-def-extended.xml\n");
    output.push_str("// DO NOT EDIT THIS FILE MANUALLY\n");
    output.push_str("// ============================================================================\n\n");
    
    output.push_str("use crate::LlrpError;\n\n");
    
    // Collect and sort parameter type numbers
    let mut param_types: Vec<u16> = def.parameters.iter()
        .map(|p| p.type_num.parse::<u16>().unwrap())
        .collect();
    param_types.sort();
    
    // Collect and sort message type numbers
    let mut message_types: Vec<u16> = def.messages.iter()
        .map(|m| m.type_num.parse::<u16>().unwrap())
        .collect();
    message_types.sort();
    
    // Generate VALID_PARAM_TYPES array
    output.push_str("/// All valid LLRP parameter type numbers from the spec\n");
    output.push_str("pub(crate) static VALID_PARAM_TYPES: &[u16] = &[\n    ");
    let param_strs: Vec<String> = param_types.iter().map(|t| t.to_string()).collect();
    output.push_str(&param_strs.join(", "));
    output.push_str("\n];\n\n");
    
    // Generate VALID_MESSAGE_TYPES array
    output.push_str("/// All valid LLRP message type numbers from the spec\n");
    output.push_str("pub(crate) static VALID_MESSAGE_TYPES: &[u16] = &[\n    ");
    let msg_strs: Vec<String> = message_types.iter().map(|t| t.to_string()).collect();
    output.push_str(&msg_strs.join(", "));
    output.push_str("\n];\n\n");
    
    // Generate is_valid_llrp_parameter_type function
    output.push_str("/// Check if a parameter type number is valid per LLRP spec\n");
    output.push_str("#[allow(dead_code)]\n");
    output.push_str("pub(crate) fn is_valid_llrp_parameter_type(type_num: u16) -> bool {\n");
    output.push_str("    VALID_PARAM_TYPES.binary_search(&type_num).is_ok()\n");
    output.push_str("}\n\n");
    
    // Generate is_valid_llrp_message_type function
    output.push_str("/// Check if a message type number is valid per LLRP spec\n");
    output.push_str("#[allow(dead_code)]\n");
    output.push_str("pub(crate) fn is_valid_llrp_message_type(type_num: u16) -> bool {\n");
    output.push_str("    VALID_MESSAGE_TYPES.binary_search(&type_num).is_ok()\n");
    output.push_str("}\n\n");
    
    // Generate parameter_type_name function (Enhanced feature)
    output.push_str("/// Get human-readable name for a parameter type number\n");
    output.push_str("pub fn parameter_type_name(type_num: u16) -> &'static str {\n");
    output.push_str("    match type_num {\n");
    for param in &def.parameters {
        let type_num = param.type_num.parse::<u16>().unwrap();
        output.push_str(&format!("        {} => \"{}\",\n", type_num, param.name));
    }
    output.push_str("        _ if type_num >= 1023 => \"Custom\",\n");
    output.push_str("        _ => \"Unknown\",\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    
    // Generate message_type_name function (Enhanced feature)
    output.push_str("/// Get human-readable name for a message type number\n");
    output.push_str("pub fn message_type_name(type_num: u16) -> &'static str {\n");
    output.push_str("    match type_num {\n");
    for msg in &def.messages {
        let type_num = msg.type_num.parse::<u16>().unwrap();
        output.push_str(&format!("        {} => \"{}\",\n", type_num, msg.name));
    }
    output.push_str("        _ => \"Unknown\",\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    
    // Generate read_string_before_params helper
    output.push_str("/// Read a bytesToEnd string field that may be followed by optional parameters.\n");
    output.push_str("/// Scans forward looking for a valid LLRP parameter header to know where the string ends.\n");
    output.push_str("/// Returns the string and the position where parameters start.\n");
    output.push_str("pub(crate) fn read_string_before_params(data: &[u8], start_pos: usize) -> Result<(String, usize), LlrpError> {\n");
    output.push_str("    let mut str_end_pos = start_pos;\n");
    output.push_str("    \n");
    output.push_str("    // Scan forward looking for a parameter header\n");
    output.push_str("    while str_end_pos + 2 <= data.len() {\n");
    output.push_str("        let type_header = u16::from_be_bytes([data[str_end_pos], data[str_end_pos + 1]]);\n");
    output.push_str("        let param_type = type_header & 0x03FF;\n");
    output.push_str("        \n");
    output.push_str("        if is_valid_llrp_parameter_type(param_type) {\n");
    output.push_str("            // Found a parameter header, stop reading string\n");
    output.push_str("            break;\n");
    output.push_str("        }\n");
    output.push_str("        str_end_pos += 1;\n");
    output.push_str("    }\n");
    output.push_str("    \n");
    output.push_str("    let string_bytes = &data[start_pos..str_end_pos];\n");
    output.push_str("    let string = String::from_utf8(string_bytes.to_vec())\n");
    output.push_str("        .map_err(|_| LlrpError::InvalidData(\"Invalid UTF-8 in string field\".to_string()))?;\n");
    output.push_str("    \n");
    output.push_str("    Ok((string, str_end_pos))\n");
    output.push_str("}\n");
    
    output
}

