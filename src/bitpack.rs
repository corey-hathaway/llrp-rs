use crate::{LlrpError, Result};
use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use std::io::{Read, Write};

/// Helper for writing bit-packed fields to a byte stream
#[derive(Debug)]
pub struct BitWriter {
    buffer: Vec<u8>,
    current_byte: u8,
    bit_pos: u8, // Position within current byte (0-7, left to right)
}

impl BitWriter {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            current_byte: 0,
            bit_pos: 0,
        }
    }

    /// Write a single bit (true = 1, false = 0)
    pub fn write_bit(&mut self, value: bool) {
        if value {
            self.current_byte |= 1 << (7 - self.bit_pos);
        }
        self.bit_pos += 1;
        
        if self.bit_pos == 8 {
            self.buffer.push(self.current_byte);
            self.current_byte = 0;
            self.bit_pos = 0;
        }
    }

    /// Write multiple bits from a value (up to 8 bits)
    pub fn write_bits(&mut self, value: u8, count: u8) {
        assert!(count <= 8, "Cannot write more than 8 bits at once");
        for i in (0..count).rev() {
            let bit = (value >> i) & 1 != 0;
            self.write_bit(bit);
        }
    }

    /// Write reserved (zero) bits
    pub fn write_reserved(&mut self, count: u8) {
        for _ in 0..count {
            self.write_bit(false);
        }
    }

    /// Flush current byte (padding with zeros if needed) and write as u8
    pub fn flush_u8<W: Write>(&mut self, writer: &mut W) -> Result<()> {
        if self.bit_pos > 0 {
            self.buffer.push(self.current_byte);
            self.current_byte = 0;
            self.bit_pos = 0;
        }
        
        if !self.buffer.is_empty() {
            writer.write_u8(self.buffer[0])?;
            self.buffer.clear();
        }
        Ok(())
    }

    /// Flush and write as u16 (big endian)
    pub fn flush_u16<W: Write>(&mut self, writer: &mut W) -> Result<()> {
        if self.bit_pos > 0 {
            self.buffer.push(self.current_byte);
            self.current_byte = 0;
            self.bit_pos = 0;
        }
        
        match self.buffer.len() {
            0 => writer.write_u16::<BigEndian>(0)?,
            1 => {
                let val = (self.buffer[0] as u16) << 8;
                writer.write_u16::<BigEndian>(val)?;
            }
            2 => {
                let val = ((self.buffer[0] as u16) << 8) | (self.buffer[1] as u16);
                writer.write_u16::<BigEndian>(val)?;
            }
            len => {
                return Err(LlrpError::InvalidData(
                    format!("BitWriter buffer overflow for u16: {} bytes", len)
                ));
            }
        }
        self.buffer.clear();
        Ok(())
    }

    /// Flush and write as u32 (big endian)
    pub fn flush_u32<W: Write>(&mut self, writer: &mut W) -> Result<()> {
        if self.bit_pos > 0 {
            self.buffer.push(self.current_byte);
            self.current_byte = 0;
            self.bit_pos = 0;
        }
        
        if self.buffer.len() > 4 {
            return Err(LlrpError::InvalidData(
                format!("BitWriter buffer overflow for u32: {} bytes", self.buffer.len())
            ));
        }
        
        let mut val = 0u32;
        for (i, &byte) in self.buffer.iter().enumerate() {
            val |= (byte as u32) << ((3 - i) * 8);
        }
        writer.write_u32::<BigEndian>(val)?;
        self.buffer.clear();
        Ok(())
    }
}

impl Default for BitWriter {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper for reading bit-packed fields from a byte stream
#[derive(Debug)]
pub struct BitReader {
    buffer: Vec<u8>,
    byte_pos: usize,
    bit_pos: u8, // Position within current byte (0-7, left to right)
}

impl BitReader {
    /// Create from a u8
    pub fn from_u8(value: u8) -> Self {
        Self {
            buffer: vec![value],
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    /// Create from a u16 (big endian)
    pub fn from_u16(value: u16) -> Self {
        Self {
            buffer: vec![(value >> 8) as u8, value as u8],
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    /// Create from a u32 (big endian)
    pub fn from_u32(value: u32) -> Self {
        Self {
            buffer: vec![
                (value >> 24) as u8,
                (value >> 16) as u8,
                (value >> 8) as u8,
                value as u8,
            ],
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    /// Read from reader and create BitReader
    pub fn read_u8<R: Read>(reader: &mut R) -> Result<Self> {
        let value = reader.read_u8()?;
        Ok(Self::from_u8(value))
    }

    pub fn read_u16<R: Read>(reader: &mut R) -> Result<Self> {
        let value = reader.read_u16::<BigEndian>()?;
        Ok(Self::from_u16(value))
    }

    pub fn read_u32<R: Read>(reader: &mut R) -> Result<Self> {
        let value = reader.read_u32::<BigEndian>()?;
        Ok(Self::from_u32(value))
    }

    /// Read a single bit
    pub fn read_bit(&mut self) -> Result<bool> {
        if self.byte_pos >= self.buffer.len() {
            return Err(LlrpError::InvalidData("BitReader: insufficient data".to_string()));
        }
        
        let byte = self.buffer[self.byte_pos];
        let bit = (byte >> (7 - self.bit_pos)) & 1 != 0;
        
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.byte_pos += 1;
            self.bit_pos = 0;
        }
        
        Ok(bit)
    }

    /// Read multiple bits as u8 (up to 8 bits)
    pub fn read_bits(&mut self, count: u8) -> Result<u8> {
        assert!(count <= 8, "Cannot read more than 8 bits at once");
        let mut value = 0u8;
        for _ in 0..count {
            value = (value << 1) | (self.read_bit()? as u8);
        }
        Ok(value)
    }

    /// Skip reserved bits
    pub fn skip_reserved(&mut self, count: u8) -> Result<()> {
        for _ in 0..count {
            self.read_bit()?;
        }
        Ok(())
    }

    /// Check if all bits have been consumed
    pub fn is_complete(&self) -> bool {
        self.byte_pos >= self.buffer.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_writer_single_byte() {
        let mut writer = BitWriter::new();
        writer.write_bit(true);   // bit 0
        writer.write_bit(false);  // bit 1
        writer.write_bit(true);   // bit 2
        writer.write_reserved(5); // bits 3-7
        
        let mut output = Vec::new();
        writer.flush_u8(&mut output).unwrap();
        
        assert_eq!(output, vec![0b10100000]);
    }

    #[test]
    fn test_bit_writer_two_bytes() {
        let mut writer = BitWriter::new();
        writer.write_bit(true);
        writer.write_bit(true);
        writer.write_reserved(14);
        
        let mut output = Vec::new();
        writer.flush_u16(&mut output).unwrap();
        
        assert_eq!(output, vec![0b11000000, 0b00000000]);
    }

    #[test]
    fn test_bit_reader() {
        let mut reader = BitReader::from_u8(0b10100000);
        
        assert_eq!(reader.read_bit().unwrap(), true);
        assert_eq!(reader.read_bit().unwrap(), false);
        assert_eq!(reader.read_bit().unwrap(), true);
        reader.skip_reserved(5).unwrap();
        
        assert!(reader.is_complete());
    }

    #[test]
    fn test_round_trip() {
        let mut writer = BitWriter::new();
        writer.write_bit(true);
        writer.write_bit(false);
        writer.write_bit(true);
        writer.write_bits(5, 3);
        writer.write_reserved(2);
        
        let mut output = Vec::new();
        writer.flush_u8(&mut output).unwrap();
        
        let mut reader = BitReader::from_u8(output[0]);
        assert_eq!(reader.read_bit().unwrap(), true);
        assert_eq!(reader.read_bit().unwrap(), false);
        assert_eq!(reader.read_bit().unwrap(), true);
        assert_eq!(reader.read_bits(3).unwrap(), 5);
        reader.skip_reserved(2).unwrap();
    }
}

