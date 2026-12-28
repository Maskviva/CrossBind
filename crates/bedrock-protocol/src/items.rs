use std::collections::HashMap;
use std::fmt;

#[derive(Debug)]
pub struct ItemTable {
    by_name: HashMap<String, i32>,
    by_id: HashMap<i32, String>,
}

impl ItemTable {
    pub fn from_registry_tsv(text: &str) -> std::result::Result<ItemTable, TableError> {
        let mut lines = text.lines().enumerate();
        let header = loop {
            match lines.next() {
                None => return Err(TableError::MissingHeader),
                Some((_, line)) if line.trim().is_empty() => continue,
                Some((_, line)) => break line,
            }
        };
        let columns: Vec<&str> = header.trim().split('\t').map(str::trim).collect();
        let (name_at, id_at) = match (
            columns.iter().position(|c| *c == "name"),
            columns.iter().position(|c| *c == "id"),
        ) {
            (Some(n), Some(i)) => (n, i),
            _ => return Err(TableError::BadHeader(header.trim().to_owned())),
        };

        let mut by_name: HashMap<String, i32> = HashMap::new();
        let mut owner: HashMap<i32, String> = HashMap::new();

        for (index, line) in lines {
            let number = index + 1;
            if line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let name = fields.get(name_at).map(|s| s.trim()).unwrap_or("");
            let raw_id = match fields.get(id_at) {
                Some(v) => v.trim(),
                None => {
                    return Err(TableError::BadRow {
                        line: number,
                        reason: "row is missing the id column".to_owned(),
                    })
                }
            };
            if name.is_empty() {
                return Err(TableError::BadRow {
                    line: number,
                    reason: "empty item name".to_owned(),
                });
            }
            let id: i32 = raw_id.parse().map_err(|_| TableError::BadRow {
                line: number,
                reason: format!("id `{raw_id}` is not an integer"),
            })?;
            if i16::try_from(id).is_err() {
                return Err(TableError::BadRow {
                    line: number,
                    reason: format!("id {id} does not fit the i16 the registry uses"),
                });
            }
            if by_name.insert(name.to_owned(), id).is_some() {
                return Err(TableError::DuplicateName {
                    name: name.to_owned(),
                });
            }
            if let Some(first) = owner.insert(id, name.to_owned()) {
                return Err(TableError::DuplicateId {
                    id,
                    first,
                    second: name.to_owned(),
                });
            }
        }

        if by_name.is_empty() {
            return Err(TableError::Empty);
        }
        Ok(ItemTable {
            by_name,
            by_id: owner,
        })
    }

    pub fn id(&self, name: &str) -> Option<i32> {
        self.by_name.get(name).copied()
    }
    pub fn name(&self, id: i32) -> Option<&str> {
        self.by_id.get(&id).map(String::as_str)
    }
    pub fn by_id(&self) -> &HashMap<i32, String> {
        &self.by_id
    }
    pub fn by_name(&self) -> &HashMap<String, i32> {
        &self.by_name
    }
    pub fn entries(&self) -> impl Iterator<Item = (&str, i32)> {
        self.by_name.iter().map(|(name, id)| (name.as_str(), *id))
    }
    pub fn len(&self) -> usize {
        self.by_name.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }
}

#[derive(Debug)]
pub enum TableError {
    MissingHeader,
    BadHeader(String),
    BadRow {
        line: usize,
        reason: String,
    },
    DuplicateName {
        name: String,
    },
    DuplicateId {
        id: i32,
        first: String,
        second: String,
    },
    Empty,
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TableError::MissingHeader => f.write_str("client item table is empty"),
            TableError::BadHeader(got) => write!(
                f,
                "client item table needs a `name` and an `id` column, got `{got}`"
            ),
            TableError::BadRow { line, reason } => {
                write!(f, "client item table line {line}: {reason}")
            }
            TableError::DuplicateName { name } => {
                write!(f, "client item table lists {name} twice")
            }
            TableError::DuplicateId { id, first, second } => write!(
                f,
                "client item table gives id {id} to both {first} and {second}"
            ),
            TableError::Empty => f.write_str("client item table has a header but no rows"),
        }
    }
}
