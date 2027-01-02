//! Reads what a compiled .NET file says about itself: its tables, names and signatures (ECMA-335, part II). The tables of a `.pdb` are the same.
//!
//! A library can come out of a project, and then it can say anything: four thousand million rows in a file of 4 KB, or a class that lies in itself. So `read`
//! goes through all of it once, and only hands on a file in which everything fits together (`Image::fault`). Nobody else has to ask again.

use std::cell::Cell;
use std::ops::Range;

/// The tables that somebody here asks for.
pub const TYPE_REF: u32 = 0x01;
pub const TYPE_DEF: u32 = 0x02;
pub const FIELD: u32 = 0x04;
pub const METHOD: u32 = 0x06;
pub const PARAM: u32 = 0x08;
pub const INTERFACE_IMPL: u32 = 0x09;
pub const MEMBER_REF: u32 = 0x0A;
pub const CONSTANT: u32 = 0x0B;
pub const ATTRIBUTE: u32 = 0x0C;
pub const CLASS_LAYOUT: u32 = 0x0F;
pub const FIELD_LAYOUT: u32 = 0x10;
pub const LOCALS: u32 = 0x11;
pub const METHOD_IMPL: u32 = 0x19;
pub const TYPE_SPEC: u32 = 0x1B;
pub const IMPL_MAP: u32 = 0x1C;
pub const FIELD_RVA: u32 = 0x1D;
pub const ASSEMBLY: u32 = 0x20;
pub const ASSEMBLY_REF: u32 = 0x23;
pub const EXPORTED_TYPE: u32 = 0x27;
pub const NESTED: u32 = 0x29;
pub const GENERIC_PARAM: u32 = 0x2A;
pub const METHOD_SPEC: u32 = 0x2B;
pub const DOCUMENT: u32 = 0x30;
pub const METHOD_LINES: u32 = 0x31;

/// What a column holds.
#[derive(Clone, Copy)]
enum Col {
    /// A number with so many bytes.
    Num(usize),
    /// A place among the names, the ids or the blobs.
    Name,
    Id,
    Blob,
    /// A row of this table.
    Row(u32),
    /// A row of one of these tables. The lowest bits say which.
    One(&'static [u32]),
}

use Col::*;

const NONE: u32 = 0x3F;
const TYPE: Col = One(&[TYPE_DEF, TYPE_REF, TYPE_SPEC]);
const METHOD_OR_REF: Col = One(&[METHOD, MEMBER_REF]);
const FILE_OR_REF: Col = One(&[0x26, ASSEMBLY_REF, EXPORTED_TYPE]);
const WITH_ATTRIBUTES: [u32; 27] = [
    METHOD, FIELD, TYPE_REF, TYPE_DEF, PARAM, INTERFACE_IMPL, MEMBER_REF, 0x00, 0x0E, 0x17, 0x14, LOCALS, 0x1A, TYPE_SPEC, ASSEMBLY, ASSEMBLY_REF, 0x26, EXPORTED_TYPE, 0x28, 0x2A,
    0x2C, METHOD_SPEC, DOCUMENT, 0x32, 0x33, 0x34, 0x35,
];

fn columns(table: u32) -> &'static [Col] {
    match table {
        0x00 => &[Num(2), Name, Id, Id, Id],
        TYPE_REF => &[One(&[0x00, 0x1A, ASSEMBLY_REF, TYPE_REF]), Name, Name],
        TYPE_DEF => &[Num(4), Name, Name, TYPE, Row(FIELD), Row(METHOD)],
        0x03 => &[Row(FIELD)],
        FIELD => &[Num(2), Name, Blob],
        0x05 => &[Row(METHOD)],
        METHOD => &[Num(4), Num(2), Num(2), Name, Blob, Row(PARAM)],
        0x07 => &[Row(PARAM)],
        PARAM => &[Num(2), Num(2), Name],
        INTERFACE_IMPL => &[Row(TYPE_DEF), TYPE],
        MEMBER_REF => &[One(&[TYPE_DEF, TYPE_REF, 0x1A, METHOD, TYPE_SPEC]), Name, Blob],
        CONSTANT => &[Num(2), One(&[FIELD, PARAM, 0x17]), Blob],
        ATTRIBUTE => &[One(&WITH_ATTRIBUTES), One(&[NONE, NONE, METHOD, MEMBER_REF, NONE]), Blob],
        0x0D => &[One(&[FIELD, PARAM]), Blob],
        0x0E => &[Num(2), One(&[TYPE_DEF, METHOD, ASSEMBLY]), Blob],
        CLASS_LAYOUT => &[Num(2), Num(4), Row(TYPE_DEF)],
        FIELD_LAYOUT => &[Num(4), Row(FIELD)],
        LOCALS | TYPE_SPEC => &[Blob],
        0x12 => &[Row(TYPE_DEF), Row(0x14)],
        0x13 => &[Row(0x14)],
        0x14 => &[Num(2), Name, TYPE],
        0x15 => &[Row(TYPE_DEF), Row(0x17)],
        0x16 => &[Row(0x17)],
        0x17 => &[Num(2), Name, Blob],
        0x18 => &[Num(2), Row(METHOD), One(&[0x14, 0x17])],
        METHOD_IMPL => &[Row(TYPE_DEF), METHOD_OR_REF, METHOD_OR_REF],
        0x1A => &[Name],
        IMPL_MAP => &[Num(2), One(&[FIELD, METHOD]), Name, Row(0x1A)],
        FIELD_RVA => &[Num(4), Row(FIELD)],
        0x1E => &[Num(4), Num(4)],
        0x1F => &[Num(4)],
        ASSEMBLY => &[Num(4), Num(8), Num(4), Blob, Name, Name],
        0x21 => &[Num(4)],
        0x22 => &[Num(4), Num(4), Num(4)],
        ASSEMBLY_REF => &[Num(8), Num(4), Blob, Name, Name, Blob],
        0x24 => &[Num(4), Row(ASSEMBLY_REF)],
        0x25 => &[Num(4), Num(4), Num(4), Row(ASSEMBLY_REF)],
        0x26 => &[Num(4), Name, Blob],
        EXPORTED_TYPE => &[Num(4), Num(4), Name, Name, FILE_OR_REF],
        0x28 => &[Num(4), Num(4), Name, FILE_OR_REF],
        NESTED => &[Row(TYPE_DEF), Row(TYPE_DEF)],
        GENERIC_PARAM => &[Num(2), Num(2), One(&[TYPE_DEF, METHOD]), Name],
        METHOD_SPEC => &[METHOD_OR_REF, Blob],
        0x2C => &[Row(GENERIC_PARAM), TYPE],
        DOCUMENT => &[Blob, Id, Blob, Id],
        METHOD_LINES => &[Row(DOCUMENT), Blob],
        0x32 => &[Row(METHOD), Row(0x35), Row(0x33), Row(0x34), Num(4), Num(4)],
        0x33 => &[Num(2), Num(2), Name],
        0x34 => &[Name, Blob],
        0x35 => &[Row(0x35), Blob],
        0x36 => &[Row(METHOD), Row(METHOD)],
        0x37 => &[One(&WITH_ATTRIBUTES), Id, Blob],
        _ => &[],
    }
}

/// How many of the lowest bits say which table it is.
fn bits_for(tables: &[u32]) -> u32 {
    (tables.len() as u32 - 1).ilog2() + 1
}

/// Does each of so many rows come to an end, if `next` says which one it leads to? One that leads back to itself never would. Each of them has a weight together
/// with all that it leads to, and that's the sum of those.
fn come_to_an_end(many: u32, next: &dyn Fn(u32) -> Option<u32>, weight: &dyn Fn(u32) -> usize) -> Option<usize> {
    // How many steps it is from each one, and the weight. 0: nobody knows yet
    let (mut known, mut all) = (vec![(0, 0); many as usize + 1], 0usize);
    for row in 1..=many {
        let (mut way, mut at) = (vec![], Some(row));
        while let Some(one) = at.filter(|one| known[*one as usize].0 == 0) {
            (way.len() < DEEPEST as usize).then(|| way.push(one))?;
            at = next(one);
        }
        let (mut deep, mut sum) = at.map_or((0, 0), |one| known[one as usize]);
        for one in way.into_iter().rev() {
            (deep, sum) = (deep + 1, sum + weight(one));
            known[one as usize] = (deep, sum);
        }
        (deep <= DEEPEST).then(|| all = all.saturating_add(sum))?;
    }
    Some(all)
}

/// The columns that say where the rows of another table begin, and those go on until the next one begins.
const LISTS: [(u32, usize); 5] = [(TYPE_DEF, 4), (TYPE_DEF, 5), (METHOD, 5), (0x12, 1), (0x15, 1)];

/// What `find` looks for, which needs these tables in order.
const IN_ORDER: [(u32, usize); 9] =
    [(INTERFACE_IMPL, 0), (CONSTANT, 1), (ATTRIBUTE, 0), (CLASS_LAYOUT, 2), (METHOD_IMPL, 0), (IMPL_MAP, 1), (FIELD_RVA, 1), (NESTED, 0), (GENERIC_PARAM, 2)];

/// Where nothing has to stand: a class without one below it, and what's in the file itself.
const MAY_BE_NONE: [(u32, usize); 3] = [(TYPE_REF, 0), (TYPE_DEF, 3), (0x28, 3)];

/// How often one thing may lie in another: a class in a class, a class below a class, or a type in a type. People never get near that, and neither do they to so
/// many methods in one class: .NET itself doesn't take more.
const DEEPEST: u32 = 100;
const MOST_IN_ONE: u32 = 0xFFFF;

#[derive(Default, Clone)]
struct Table {
    at: usize,
    rows: u32,
    row_size: usize,
    /// Where each column begins, and how many bytes it has.
    columns: Vec<(usize, usize)>,
}

/// One file. Whatever isn't in it reads as 0 or nothing.
#[derive(Default)]
pub struct Image {
    data: Vec<u8>,
    /// Where each part lies while the program runs, how long it is, and where in the file.
    parts: Vec<(u32, u32, u32)>,
    names: Range<usize>,
    texts: Range<usize>,
    blobs: Range<usize>,
    ids: Range<usize>,
    tables: Vec<Table>,
}

fn number(data: &[u8], at: usize, bytes: usize) -> u32 {
    data.get(at..at + bytes.min(4)).map_or(0, |all| all.iter().rev().fold(0, |sum, one| sum << 8 | *one as u32))
}

impl Image {
    /// `Err`: why nobody can read it.
    pub fn read(data: Vec<u8>) -> Result<Image, String> {
        let mut image = Image { data, ..Image::default() };
        image.open().ok_or("there's no .NET code in it, or only the beginning of some")?;
        // A `.pdb` only ever comes from the compiler itself
        match image.fault().filter(|_| image.data.starts_with(b"MZ")) {
            Some(one) => Err(one),
            None => Ok(image),
        }
    }

    fn open(&mut self) -> Option<()> {
        let mut root = 0;
        if self.data.starts_with(b"MZ") {
            let head = self.num(0x3C, 4) as usize + 4;
            let more = head + 20;
            let folders = more + if self.num(more, 2) == 0x20B { 112 } else { 96 };
            let parts = more + self.num(head + 16, 2) as usize;
            for at in (0..self.num(head + 2, 2) as usize).map(|one| parts + one * 40) {
                self.parts.push((self.num(at + 12, 4), self.num(at + 8, 4).max(self.num(at + 16, 4)), self.num(at + 20, 4)));
            }
            let net = self.place(self.num(folders + 14 * 8, 4))?;
            root = self.place(self.num(net + 8, 4))?;
        }
        self.data.get(root..)?.starts_with(b"BSJB").then_some(())?;
        let mut at = root + 16 + self.num(root + 12, 4) as usize;
        let (many, mut tables, mut pdb) = (self.num(at + 2, 2), 0..0, 0);
        at += 4;
        for _ in 0..many {
            let begins = root + self.num(at, 4) as usize;
            let whole = begins..begins + self.num(at + 4, 4) as usize;
            self.data.get(whole.clone())?;
            // No name has more than 32 signs
            let rest = self.data.get(at + 8..)?;
            let name = rest[..rest.len().min(32)].split(|one| *one == 0).next()?;
            let size = name.len();
            match name {
                b"#~" => tables = whole,
                b"#Strings" => self.names = whole,
                b"#US" => self.texts = whole,
                b"#Blob" => self.blobs = whole,
                b"#GUID" => self.ids = whole,
                b"#Pdb" => pdb = begins,
                _ => {}
            }
            at += 8 + (size + 4 & !3);
        }
        (!tables.is_empty()).then(|| self.read_tables(tables, pdb))?
    }

    /// `None`: the file isn't long enough for as many rows as it says that it has.
    fn read_tables(&mut self, from: Range<usize>, pdb: usize) -> Option<()> {
        let mut rows = [0; 64];
        // The numbers of rows of the tables in the set, one after the other
        let count = |rows: &mut [u32; 64], set: usize, mut at: usize| {
            for table in (0..64).filter(|one| self.num(set + one / 8, 1) >> (one % 8) & 1 == 1) {
                rows[table] = self.num(at, 4);
                at += 4;
            }
            at
        };
        if pdb > 0 {
            count(&mut rows, pdb + 24, pdb + 32); // the tables of the file that it belongs to
        }
        let theirs = rows;
        let mut at = count(&mut rows, from.start + 8, from.start + 24);
        let wide = self.num(from.start + 6, 1);
        let by = |is_wide: bool| if is_wide { 4 } else { 2 };
        let mut tables = vec![];
        for table in 0..64 {
            let mut one = Table { at, rows: if rows[table as usize] == theirs[table as usize] && pdb > 0 && table < DOCUMENT { 0 } else { rows[table as usize] }, ..Table::default() };
            for column in columns(table) {
                let size = match column {
                    Num(size) => *size,
                    Name => by(wide & 1 != 0),
                    Id => by(wide & 2 != 0),
                    Blob => by(wide & 4 != 0),
                    Row(table) => by(rows[*table as usize] > 0xFFFF),
                    One(all) => by(all.iter().any(|one| rows[*one as usize] >> (16 - bits_for(all)) > 0)),
                };
                one.columns.push((one.row_size, size));
                one.row_size += size;
            }
            // Where a table ends that nobody knows, nobody knows either
            (one.rows == 0 || one.row_size > 0).then_some(())?;
            at += one.rows as usize * one.row_size;
            tables.push(one);
        }
        self.tables = tables;
        (at <= from.end).then_some(())
    }

    /// What in here can't be true. Without one of these, .NET wouldn't run it either, or only as long as nobody gets near that place. Whoever reads it later
    /// counts on all of them: what somebody names is there, whatever leads from row to row comes to an end, a signature can be read to its end, what gets
    /// looked up by its order is in order, and going through all of it once takes no longer than a file of this size should take.
    fn fault(&self) -> Option<String> {
        let place = |table: u32, row: u32, column: usize| format!("row {row} of table {table:#04x}, column {column}");
        if self.rows(0) != 1 || self.rows(ASSEMBLY) > 1 || self.rows(TYPE_DEF) == 0 {
            return Some("it doesn't say what it is".into());
        }
        // With these tables, the lists lead to somewhere else
        if [0x03, 0x05, 0x07, 0x13, 0x16].iter().any(|one| self.rows(*one) > 0) {
            return Some("its tables are made for an editor, and nobody here reads those".into());
        }
        // A million rows can all have the same name, and that can be a million signs long. In real files, all of it together is about twice the file
        let left = Cell::new(self.data.len() * 8 + (1 << 20));
        let spend = |size: usize| left.replace(left.get().saturating_sub(size)) > size;
        let names = &self.data[self.names.clone()];
        let is_name = |raw: u32| {
            let rest = names.get(raw as usize..).unwrap_or_default();
            memchr::memchr(0, rest).is_some_and(|end| spend(end) && std::str::from_utf8(&rest[..end]).is_ok())
        };
        let is_blob = |raw: u32| Strict(self.data.get(self.blobs.start + raw as usize..self.blobs.end).unwrap_or_default()).part().is_some_and(|one| spend(one.len()));
        let ids = (self.ids.len() / 16) as u32;
        for (table, column, kind) in (0..64).flat_map(|table| columns(table).iter().enumerate().map(move |one| (table, one.0, one.1))) {
            let (is_list, may_be_none) = (LISTS.contains(&(table, column)), MAY_BE_NONE.contains(&(table, column)));
            let is_fine = |row: &u32| {
                let raw = self.raw(table, *row, column);
                match kind {
                    Num(_) => true,
                    Id => raw <= ids,
                    Name => raw == 0 || is_name(raw),
                    Blob => raw == 0 || is_blob(raw),
                    Row(other) if is_list => {
                        let next = if *row < self.rows(table) { self.raw(table, row + 1, column) } else { self.rows(*other) + 1 };
                        // The first class has the first method
                        let is_first = *row == 1 && matches!(table, TYPE_DEF | METHOD);
                        raw > 0 && raw <= next && next - raw <= MOST_IN_ONE && (raw == 1 || !is_first)
                    }
                    Row(other) => raw > 0 && raw <= self.rows(*other),
                    One(all) => if raw >> bits_for(all) == 0 { may_be_none } else { self.has(self.cell(table, *row, column)) },
                }
            };
            if let Some(row) = (1..=self.rows(table)).find(|one| !is_fine(one)) {
                return Some(format!("{} leads nowhere", place(table, row, column)));
            }
        }
        for (table, column) in IN_ORDER {
            let mut same = 1;
            for row in 2..=self.rows(table) {
                let (before, now) = (self.raw(table, row - 1, column), self.raw(table, row, column));
                same = if before == now { same + 1 } else { 1 };
                if before > now || same > MOST_IN_ONE {
                    return Some(format!("{} {}", place(table, row, column), if before > now { "isn't in order" } else { "has more than 65,535 of its kind" }));
                }
            }
        }
        let same = |table: u32, token: u32| (token >> 24 == table).then_some(token & 0xFF_FFFF);
        // A class can be below another one with types filled in
        let below = |row: u32| {
            let base = self.cell(TYPE_DEF, row, 3);
            let mut from = Bytes(if base >> 24 == TYPE_SPEC { self.blob(TYPE_SPEC, base & 0xFF_FFFF, 0) } else { &[] });
            same(TYPE_DEF, if (from.byte(), from.byte()) == (0x15, 0x12) { from.token() } else { base })
        };
        let outer = |row: u32| Some(self.cell(NESTED, self.find(NESTED, 0, row).next()?, 1));
        // Whoever asks for the name of a class gets those of all that it lies in, too
        let long = |table: u32| move |row: u32| self.name(table, row, 1).len() + self.name(table, row, 2).len() + 1;
        let ways: [(u32, &dyn Fn(u32) -> Option<u32>, &dyn Fn(u32) -> usize); 4] = [
            (TYPE_DEF, &outer, &long(TYPE_DEF)),
            (TYPE_DEF, &below, &|_| 0),
            (TYPE_REF, &|row| same(TYPE_REF, self.cell(TYPE_REF, row, 0)), &long(TYPE_REF)),
            (EXPORTED_TYPE, &|row| same(EXPORTED_TYPE, self.cell(EXPORTED_TYPE, row, 4)), &|_| 0),
        ];
        if let Some(one) = ways.iter().find(|one| !come_to_an_end(self.rows(one.0), one.1, one.2).is_some_and(spend)) {
            return Some(format!("something in table {:#04x} lies more than {DEEPEST} deep, or in itself", one.0));
        }
        for (table, column) in [(FIELD, 2), (METHOD, 4), (MEMBER_REF, 2), (LOCALS, 0), (0x17, 2), (TYPE_SPEC, 0), (METHOD_SPEC, 1)] {
            if let Some(row) = (1..=self.rows(table)).find(|row| self.signature(table, self.blob(table, *row, column)).is_none()) {
                return Some(format!("{} is no signature", place(table, row, column)));
            }
        }
        // Many methods can have the same code. Whether that makes sense only matters to whoever looks at it: `Body::fits`
        let of_code = |row: u32| {
            let code = self.from(Some(self.cell(METHOD, row, 0)).filter(|one| *one > 0)?)?;
            let is_short = code.first()? & 3 == 2;
            let locals = if is_short { 0 } else { number(code, 8, 4) };
            Some(if is_short { code[0] as usize >> 2 } else { number(code, 4, 4) as usize }.min(code.len()) + if locals >> 24 == LOCALS { self.blob(LOCALS, locals & 0xFF_FFFF, 0).len() } else { 0 })
        };
        (!(1..=self.rows(METHOD)).all(|row| spend(of_code(row).unwrap_or(0)))).then(|| "there's far more code in it than it's long".into())
    }

    /// Is there such a row?
    pub fn has(&self, token: u32) -> bool {
        let row = token & 0xFF_FFFF;
        row > 0 && row <= self.rows(token >> 24)
    }

    /// Goes through the signature of something in this table, without asking what the types in it are.
    fn signature(&self, table: u32, blob: &[u8]) -> Option<()> {
        let mut from = Strict(blob);
        match (table, blob.first()? & 0xF) {
            (TYPE_SPEC, _) => self.type_in(&mut from, 0)?,
            (METHOD_SPEC, 0x0A) | (LOCALS, 0x07) => {
                from.byte()?;
                for _ in 0..from.number()? {
                    self.type_in(&mut from, 0)?;
                }
            }
            (FIELD | MEMBER_REF | LOCALS, 0x06) => {
                from.byte()?;
                self.type_in(&mut from, 0)?;
            }
            (0x17, 0x08) | (METHOD | MEMBER_REF | LOCALS, 0..=5 | 9 | 0xB) => self.function_in(&mut from, 0)?,
            _ => return None,
        }
        from.0.is_empty().then_some(())
    }

    fn function_in(&self, from: &mut Strict, deep: u32) -> Option<()> {
        if from.byte()? & 0x10 != 0 {
            from.number()?;
        }
        // What it gives comes first
        for _ in 0..=from.number()? {
            self.type_in(from, deep)?;
        }
        Some(())
    }

    fn type_in(&self, from: &mut Strict, deep: u32) -> Option<()> {
        (deep < DEEPEST).then_some(())?;
        // Only what's written here counts: whatever leads to another signature could lead back
        let class = |from: &mut Strict| {
            let token = from.number()?;
            (token & 3 < 2 && self.has([TYPE_DEF, TYPE_REF][token as usize & 1] << 24 | token >> 2)).then_some(())
        };
        match from.byte()? {
            0x01..=0x0E | 0x16 | 0x18 | 0x19 | 0x1C => {}
            0x0F | 0x10 | 0x1D | 0x41 | 0x45 => self.type_in(from, deep + 1)?,
            0x11 | 0x12 => class(from)?,
            0x13 | 0x1E => _ = from.number()?,
            0x14 => {
                self.type_in(from, deep + 1)?;
                let many = from.number().filter(|one| (1..=32).contains(one))?;
                for _ in 0..2 {
                    for _ in 0..from.number().filter(|one| *one <= many)? {
                        from.number()?;
                    }
                }
            }
            0x15 => {
                matches!(from.byte()?, 0x11 | 0x12).then_some(())?;
                class(from)?;
                for _ in 0..from.number()? {
                    self.type_in(from, deep + 1)?;
                }
            }
            0x1B => self.function_in(from, deep + 1)?,
            0x1F | 0x20 => {
                class(from)?;
                self.type_in(from, deep + 1)?;
            }
            _ => return None,
        }
        Some(())
    }

    fn num(&self, at: usize, bytes: usize) -> u32 {
        number(&self.data, at, bytes)
    }

    /// Where something lies in the file that has this address while the program runs.
    fn place(&self, address: u32) -> Option<usize> {
        let part = self.parts.iter().find(|one| address >= one.0 && address - one.0 < one.1)?;
        Some((address - part.0) as usize + part.2 as usize)
    }

    /// Everything from this address on.
    pub fn from(&self, address: u32) -> Option<&[u8]> {
        self.data.get(self.place(address)?..)
    }

    pub fn rows(&self, table: u32) -> u32 {
        self.tables.get(table as usize).map_or(0, |one| one.rows)
    }

    fn raw(&self, table: u32, row: u32, column: usize) -> u32 {
        let one = &self.tables[table as usize];
        if row == 0 || row > one.rows {
            return 0;
        }
        let (at, size) = one.columns[column];
        self.num(one.at + (row as usize - 1) * one.row_size + at, size)
    }

    /// The number that the compiler has given to exactly this file. Another build has another one, even of the same source with other options.
    pub fn id(&self) -> Option<&[u8]> {
        self.data.get(self.ids.clone())?.chunks_exact(16).nth((self.raw(0x00, 1, 2) as usize).checked_sub(1)?)
    }

    /// For which machine and system it's made, as it stands at the beginning of the file: 0x8664 for x64, turned around by 0x7B79 if that's Linux. What runs everywhere has 0x14C.
    pub fn machine(&self) -> u32 {
        self.num(self.num(0x3C, 4) as usize + 4, 2)
    }

    /// The four numbers of this library's own version.
    pub fn version(&self) -> Vec<u32> {
        let own = &self.tables[ASSEMBLY as usize];
        let at = own.at + own.columns.get(1).map_or(0, |one| one.0);
        (0..4).filter(|_| own.rows > 0).map(|part| self.num(at + part * 2, 2)).collect()
    }

    /// Rows begin with 1. If it can be a row of several tables, it's a token: the table in the upper 8 bits, and 0 for none.
    pub fn cell(&self, table: u32, row: u32, column: usize) -> u32 {
        let raw = self.raw(table, row, column);
        let One(all) = columns(table)[column] else { return raw };
        let bits = bits_for(all);
        match (all.get(raw as usize & ((1 << bits) - 1)), raw >> bits) {
            (Some(&table), row) if row > 0 && table != NONE => table << 24 | row,
            _ => 0,
        }
    }

    pub fn name(&self, table: u32, row: u32, column: usize) -> &str {
        let from = self.names.start + self.raw(table, row, column) as usize;
        let rest = self.data.get(from..self.names.end).unwrap_or_default();
        std::str::from_utf8(&rest[..memchr::memchr(0, rest).unwrap_or(0)]).unwrap_or("?")
    }

    pub fn blob(&self, table: u32, row: u32, column: usize) -> &[u8] {
        self.blob_at(self.raw(table, row, column))
    }

    pub fn blob_at(&self, at: u32) -> &[u8] {
        Strict(self.data.get(self.blobs.start + at as usize..self.blobs.end).unwrap_or_default()).part().unwrap_or_default()
    }

    /// A text in the code, with its token.
    pub fn text(&self, token: u32) -> Vec<u16> {
        let all = Strict(self.data.get(self.texts.start + (token & 0xFF_FFFF) as usize..self.texts.end).unwrap_or_default()).part();
        all.unwrap_or_default().chunks_exact(2).map(|two| u16::from_le_bytes([two[0], two[1]])).collect()
    }

    /// The rows of another table that belong to this one, if the column says where they begin.
    pub fn list(&self, table: u32, row: u32, column: usize) -> std::ops::Range<u32> {
        let Row(other) = columns(table)[column] else { return 0..0 };
        let end = if row < self.rows(table) { self.raw(table, row + 1, column) } else { self.rows(other) + 1 };
        self.raw(table, row, column)..end
    }

    /// The rows with this value (or token) in a column that the table is sorted by.
    pub fn find(&self, table: u32, column: usize, value: u32) -> std::ops::Range<u32> {
        let raw = match columns(table)[column] {
            One(all) => (value & 0xFF_FFFF) << bits_for(all) | all.iter().position(|one| *one == value >> 24).unwrap_or(0) as u32,
            _ => value,
        };
        let first = |is_before: &dyn Fn(u32) -> bool| {
            let (mut low, mut high) = (1, self.rows(table) + 1);
            while low < high {
                let middle = (low + high) / 2;
                if is_before(self.raw(table, middle, column)) { low = middle + 1 } else { high = middle }
            }
            low
        };
        first(&|one| one < raw)..first(&|one| one <= raw)
    }
}

/// Where things lie in the file, for tests that break one.
#[cfg(test)]
impl Image {
    pub fn cell_at(&self, table: u32, row: u32, column: usize) -> Range<usize> {
        let one = &self.tables[table as usize];
        let (at, size) = one.columns[column];
        let begins = one.at + (row as usize - 1) * one.row_size + at;
        begins..begins + size
    }

    /// Without the length in front of it.
    pub fn blob_place(&self, table: u32, row: u32, column: usize) -> Range<usize> {
        let blob = self.blob(table, row, column).as_ptr_range();
        let begins = blob.start as usize - self.data.as_ptr() as usize;
        begins..begins + (blob.end as usize - blob.start as usize)
    }

    pub fn width(&self, table: u32) -> usize {
        self.tables[table as usize].columns.len()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Names, texts, blobs, and all tables.
    pub fn places(&self) -> [Range<usize>; 4] {
        let tables = self.tables[0].at..self.tables.last().map_or(0, |one| one.at + one.rows as usize * one.row_size);
        [self.names.clone(), self.texts.clone(), self.blobs.clone(), tables]
    }

    /// Where the number of rows of this table stands.
    pub fn rows_at(&self, table: u32) -> Range<usize> {
        let many = self.tables.iter().filter(|one| one.rows > 0).count();
        let begins = self.tables[0].at - 4 * (many - self.tables[..table as usize].iter().filter(|one| one.rows > 0).count());
        begins..begins + 4
    }
}

/// The same as `Bytes`, and it says so if nothing is left.
struct Strict<'a>(&'a [u8]);

impl<'a> Strict<'a> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn number(&mut self) -> Option<u32> {
        let size = match self.0.first()? { ..0x80 => 1, 0x80..0xC0 => 2, 0xC0..0xE0 => 4, _ => return None };
        let (own, rest) = self.0.split_at_checked(size)?;
        self.0 = rest;
        Some(Bytes(own).number())
    }

    /// Something that begins with its own length.
    fn part(&mut self) -> Option<&'a [u8]> {
        let size = self.number()?;
        self.0.get(..size as usize)
    }
}

/// Takes numbers from the front, as signatures and lists of lines have them.
#[derive(Clone, Copy)]
pub struct Bytes<'a>(pub &'a [u8]);

impl Bytes<'_> {
    pub fn byte(&mut self) -> u8 {
        let one = self.0.first().copied().unwrap_or(0);
        self.0 = self.0.get(1..).unwrap_or_default();
        one
    }

    fn sized(&mut self) -> (u32, u32) {
        let first = self.byte() as u32;
        let (value, more, bits) = if first < 0x80 { (first, 0, 7) } else if first < 0xC0 { (first & 0x3F, 1, 14) } else { (first & 0x1F, 3, 29) };
        ((0..more).fold(value, |sum, _| sum << 8 | self.byte() as u32), bits)
    }

    pub fn number(&mut self) -> u32 {
        self.sized().0
    }

    /// With a sign, which stands in the lowest bit.
    pub fn signed(&mut self) -> i32 {
        let (value, bits) = self.sized();
        (value >> 1) as i32 - ((value & 1) << (bits - 1)) as i32
    }

    /// A type in a signature: a token.
    pub fn token(&mut self) -> u32 {
        let value = self.number();
        [TYPE_DEF, TYPE_REF, TYPE_SPEC][(value as usize & 3).min(2)] << 24 | value >> 2
    }
}
