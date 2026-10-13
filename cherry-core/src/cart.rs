//! Cartridge images: `.sms`, `.gg` (and `.sg`), the header, and which machine and region to be.
//!
//! The header (SMS Power! "ROM Header") is 16 bytes at 7FF0h, 3FF0h or 1FF0h: "TMR SEGA", two
//! reserved bytes, a checksum, the BCD product code, the version and, in the last byte, the
//! region/system code (high nibble) and the ROM size code (low nibble). Japanese SMS carts often
//! have none.
//!
//! The mapper: Sega's, unless the cart carries a Codemasters header (SMS Power! "Codemasters
//! header": at 7FE0h the bank count, a BCD date, a checksum word and its complement, which sum
//! to zero, then six zero bytes), which means the Codemasters mapper (SMS Power! "Mappers").

/// How the cart maps its ROM (and RAM) into the Z80's space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub enum Mapper {
    /// FFFC-FFFF, the first 1K fixed, cart RAM in slot 2.
    #[default]
    Sega,
    /// A register at the start of each slot (writes anywhere in it), no fixed 1K; 8K of cart
    /// RAM at A000-BFFF when 4000h's bit 7 is set (Ernie Els Golf).
    Codemasters,
}

/// The machine a cart runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub enum System {
    /// Master System (Mark III in Japan).
    Sms,
    /// Game Gear in GG mode.
    Gg,
    /// SG-1000 (only if it lands; TMS9918 modes).
    Sg,
}

/// Japanese (domestic) or export hardware: what port 3F's TH read-back tells the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub enum Region {
    Japan,
    Export,
}

/// The cart's 16-byte header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// Where "TMR SEGA" was found: 7FF0h, 3FF0h or 1FF0h.
    pub offset: usize,
    pub checksum: u16,
    pub product: u32,
    pub version: u8,
    /// The high nibble of the last byte: 3 SMS Japan, 4 SMS export, 5 GG Japan, 6 GG export,
    /// 7 GG international.
    pub region_code: u8,
    /// The low nibble: the ROM size code.
    pub size_code: u8,
}

impl Header {
    /// Finds and parses the header.
    pub fn find(rom: &[u8]) -> Option<Header> {
        [0x7FF0, 0x3FF0, 0x1FF0].into_iter().find_map(|o| {
            let h = rom.get(o..o + 16)?;
            if &h[..8] != b"TMR SEGA" {
                return None;
            }
            let bcd = |b: u8| (b >> 4) as u32 * 10 + (b & 0x0F) as u32;
            Some(Header {
                offset: o,
                checksum: u16::from_le_bytes([h[10], h[11]]),
                product: bcd(h[12]) + bcd(h[13]) * 100 + (h[14] >> 4) as u32 * 10_000,
                version: h[14] & 0x0F,
                region_code: h[15] >> 4,
                size_code: h[15] & 0x0F,
            })
        })
    }

    /// The system the region code names, if it names one.
    pub fn system(&self) -> Option<System> {
        match self.region_code {
            3 | 4 => Some(System::Sms),
            5..=7 => Some(System::Gg),
            _ => None,
        }
    }

    /// The region the code names (GG international counts as export).
    pub fn region(&self) -> Option<Region> {
        match self.region_code {
            3 | 5 => Some(Region::Japan),
            4 | 6 | 7 => Some(Region::Export),
            _ => None,
        }
    }
}

/// Why a cart did not load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CartError {
    Empty,
    TooBig(usize),
}

impl std::fmt::Display for CartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CartError::Empty => write!(f, "the image is empty"),
            CartError::TooBig(n) => write!(f, "the image is {n} bytes; the largest supported is 4 MB"),
        }
    }
}

impl std::error::Error for CartError {}

/// A loaded cart: the ROM (padded to whole 16K banks), its header, and the machine and region it
/// will run as.
#[derive(Clone, Debug)]
pub struct Cart {
    pub rom: Vec<u8>,
    pub header: Option<Header>,
    pub system: System,
    pub region: Region,
    pub mapper: Mapper,
}

/// True when `rom` carries a Codemasters header at 7FE0h: a bank count of 1 to the ROM's banks,
/// a non-zero checksum word whose complement word sums with it to 10000h, and 7FEA-7FEF zero.
pub fn has_codemasters_header(rom: &[u8]) -> bool {
    if rom.len() < 0x8000 {
        return false;
    }
    let h = &rom[0x7FE0..0x7FF0];
    let sum = u16::from_le_bytes([h[6], h[7]]);
    let comp = u16::from_le_bytes([h[8], h[9]]);
    let banks = h[0] as usize;
    sum != 0 && sum.wrapping_add(comp) == 0 && h[10..].iter().all(|&b| b == 0) && (1..=rom.len() / 0x4000).contains(&banks)
}

impl Cart {
    /// Loads an image. `ext` is the file extension (`sms`, `gg`, `sg`, any case), which decides
    /// the system; without one the header's region code does. The region comes from the header
    /// (a cart without one is export) and can be overridden afterwards. A 512-byte copier header
    /// (size = 16K * n + 512) is dropped.
    pub fn load(image: &[u8], ext: Option<&str>) -> Result<Cart, CartError> {
        let mut rom = image;
        if rom.len() % 0x4000 == 512 {
            rom = &rom[512..];
        }
        if rom.is_empty() {
            return Err(CartError::Empty);
        }
        if rom.len() > 4 << 20 {
            return Err(CartError::TooBig(rom.len()));
        }
        let header = Header::find(rom);
        let by_ext = ext.and_then(|e| match e.to_ascii_lowercase().as_str() {
            "sms" | "mk3" => Some(System::Sms),
            "gg" => Some(System::Gg),
            "sg" | "sc" => Some(System::Sg),
            _ => None,
        });
        let system = by_ext.or_else(|| header.as_ref().and_then(Header::system)).unwrap_or(System::Sms);
        let region = header.as_ref().and_then(Header::region).unwrap_or(Region::Export);
        // Whole 16K banks, filled with FFh (an open bus on the missing tail).
        let banks = rom.len().div_ceil(0x4000);
        let mut padded = rom.to_vec();
        padded.resize(banks * 0x4000, 0xFF);
        let mapper = if has_codemasters_header(&padded) { Mapper::Codemasters } else { Mapper::Sega };
        Ok(Cart { rom: padded, header, system, region, mapper })
    }

    /// Applies the region a file name's tags name ([`region_from_name`]), if they name one. The
    /// order is: the settings override (applied by the caller after this), then the file name,
    /// then the header (Japanese SMS carts often carry export headers).
    pub fn apply_name_region(&mut self, file_name: &str) {
        if let Some(r) = region_from_name(file_name) {
            self.region = r;
        }
    }

    /// The number of 16K ROM banks.
    pub fn banks(&self) -> usize {
        self.rom.len() / 0x4000
    }
}

/// The region a No-Intro / RomM style file name names: a parenthesised tag list whose entries are
/// all Japanese (`Japan`, `JP`, `J`) means Japan; one naming Japan with another region
/// (`(Japan, USA)`) or none at all means the name does not decide.
pub fn region_from_name(file_name: &str) -> Option<Region> {
    let mut japan = false;
    let mut other = false;
    let mut rest = file_name;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')') else { break };
        for tag in rest[open + 1..open + close].split(',') {
            match tag.trim().to_ascii_lowercase().as_str() {
                "japan" | "jp" | "j" => japan = true,
                "usa" | "us" | "u" | "europe" | "eu" | "e" | "world" | "w" | "brazil" | "br" | "b" | "korea" | "k" | "australia" | "uk" => {
                    other = true
                }
                _ => {}
            }
        }
        rest = &rest[open + close + 1..];
    }
    (japan && !other).then_some(Region::Japan)
}

/// The TV system a file name implies (Auto in the frontend, and compat.rs): PAL when every region
/// tag it names is a PAL country (Europe, Australia, the European countries), NTSC when it names
/// none or any other (USA, Japan, World, Korea, and Brazil, whose PAL-M is 60 Hz: NTSC timing).
/// A Game Gear is always NTSC (its LCD runs at 60 Hz everywhere): pass `system`.
pub fn pal_from_name(file_name: &str, system: System) -> bool {
    if system == System::Gg {
        return false;
    }
    let mut pal = false;
    let mut ntsc = false;
    let mut rest = file_name;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')') else { break };
        for tag in rest[open + 1..open + close].split(',') {
            match tag.trim().to_ascii_lowercase().as_str() {
                "europe" | "eu" | "e" | "australia" | "uk" | "germany" | "france" | "spain" | "italy" | "netherlands" | "sweden"
                | "scandinavia" | "portugal" | "greece" => pal = true,
                "usa" | "us" | "u" | "japan" | "jp" | "j" | "world" | "w" | "brazil" | "br" | "b" | "korea" | "k" | "asia" | "canada"
                | "taiwan" => ntsc = true,
                _ => {}
            }
        }
        rest = &rest[open + close + 1..];
    }
    pal && !ntsc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tv_system_from_file_names() {
        assert!(pal_from_name("Micro Machines (Europe).sms", System::Sms));
        assert!(pal_from_name("Asterix (Europe) (En,Fr) (Rev 1).sms", System::Sms));
        assert!(!pal_from_name("Phantasy Star (USA, Europe) (Rev A).sms", System::Sms));
        assert!(!pal_from_name("Sonic The Hedgehog (USA, Europe, Brazil) (En).sms", System::Sms));
        assert!(!pal_from_name("Hokuto no Ken (Japan).sms", System::Sms));
        assert!(!pal_from_name("Some Game (Brazil).sms", System::Sms), "PAL-M is 60 Hz");
        assert!(!pal_from_name("Game.sms", System::Sms));
        assert!(!pal_from_name("Columns (Europe).gg", System::Gg), "a Game Gear is always 60 Hz");
    }

    #[test]
    fn region_from_file_names() {
        assert_eq!(region_from_name("Phantasy Star (JP) (1987) (Role Playing Game) (Sega Master System).sms"), Some(Region::Japan));
        assert_eq!(region_from_name("Hokuto no Ken (Japan).sms"), Some(Region::Japan));
        assert_eq!(region_from_name("Sonic The Hedgehog (Japan, USA) (En).gg"), None);
        assert_eq!(region_from_name("Phantasy Star (USA, Europe) (Rev A).sms"), None);
        assert_eq!(region_from_name("Japanese Golf.sms"), None);
    }

    fn rom_with_header(size: usize, last: u8) -> Vec<u8> {
        let mut r = vec![0u8; size];
        r[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
        r[0x7FFA] = 0x34;
        r[0x7FFB] = 0x12;
        r[0x7FFC] = 0x26;
        r[0x7FFD] = 0x70;
        r[0x7FFE] = 0x21;
        r[0x7FFF] = last;
        r
    }

    #[test]
    fn header_fields() {
        let c = Cart::load(&rom_with_header(0x20000, 0x4F), Some("SMS")).unwrap();
        let h = c.header.unwrap();
        assert_eq!((h.offset, h.checksum, h.product, h.version), (0x7FF0, 0x1234, 27026, 1));
        assert_eq!((h.region_code, h.size_code), (4, 0xF));
        assert_eq!((c.system, c.region, c.rom.len()), (System::Sms, Region::Export, 0x20000));
    }

    #[test]
    fn system_from_extension_then_header() {
        let r = rom_with_header(0x8000, 0x5C);
        assert_eq!(Cart::load(&r, None).unwrap().system, System::Gg);
        assert_eq!(Cart::load(&r, Some("sms")).unwrap().system, System::Sms);
        assert_eq!(Cart::load(&r, None).unwrap().region, Region::Japan);
    }

    #[test]
    fn no_header_is_export_sms_and_copier_header_dropped() {
        let mut r = vec![0xAAu8; 512];
        r.extend(vec![0u8; 0x8000]);
        let c = Cart::load(&r, None).unwrap();
        assert!(c.header.is_none());
        assert_eq!((c.system, c.region, c.rom.len(), c.rom[0]), (System::Sms, Region::Export, 0x8000, 0));
    }

    #[test]
    fn short_images_pad_to_a_bank() {
        let c = Cart::load(&[1, 2, 3], Some("sg")).unwrap();
        assert_eq!((c.rom.len(), c.rom[3], c.system), (0x4000, 0xFF, System::Sg));
    }
}
