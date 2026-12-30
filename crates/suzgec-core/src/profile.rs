//! Profiller: her biri ayrı bir SQLite dosyası.

use crate::{
    db::Db,
    error::{Error, Result},
    random_token,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profiles {
    pub active: String,
    pub list: Vec<Profile>,
    #[serde(skip)]
    dir: PathBuf,
}

impl Profiles {
    pub fn load(dir: &Path, default_name: &str) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let read = std::fs::read(dir.join("profiles.json")).ok().and_then(|b| serde_json::from_slice::<Profiles>(&b).ok());
        let mut p = read.unwrap_or(Profiles { active: String::new(), list: Vec::new(), dir: PathBuf::new() });
        p.dir = dir.to_owned();
        p.list.retain(|x| valid_id(&x.id));
        // Liste dosyası bozulsa bile diskteki veritabanları kaybolmuş görünmesin.
        if let Ok(rd) = std::fs::read_dir(dir) {
            for f in rd.flatten() {
                let path = f.path();
                let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
                if path.extension().is_some_and(|e| e == "db") && valid_id(&id) && !p.list.iter().any(|x| x.id == id) {
                    let name = if id == "main" { default_name.to_owned() } else { id.clone() };
                    p.list.push(Profile { id, name });
                }
            }
        }
        if p.list.is_empty() {
            p.list.push(Profile { id: "main".into(), name: default_name.into() });
        }
        if !p.list.iter().any(|x| x.id == p.active) {
            p.active = p.list[0].id.clone();
        }
        p.save()?;
        Ok(p)
    }

    fn save(&self) -> Result<()> {
        let tmp = self.dir.join("profiles.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        Ok(std::fs::rename(tmp, self.dir.join("profiles.json"))?)
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.db"))
    }

    pub fn open_active(&self) -> Result<Db> {
        Db::open(&self.path(&self.active))
    }

    fn name(&self, name: &str, except: &str) -> Result<String> {
        let n = name.trim();
        if n.is_empty() {
            return Err(Error::Invalid("emptyName".into()));
        }
        if self.list.iter().any(|p| p.id != except && p.name.eq_ignore_ascii_case(n)) {
            return Err(Error::Duplicate(n.into()));
        }
        Ok(n.to_owned())
    }

    pub fn create(&mut self, name: &str) -> Result<String> {
        let name = self.name(name, "")?;
        let id = random_token(10).to_lowercase();
        Db::open(&self.path(&id))?;
        self.list.push(Profile { id: id.clone(), name });
        self.save()?;
        Ok(id)
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<()> {
        let name = self.name(name, id)?;
        self.list.iter_mut().find(|p| p.id == id).ok_or(Error::NotFound)?.name = name;
        self.save()
    }

    /// Önce veritabanı açılır; açılamazsa etkin profil değişmez.
    pub fn switch(&mut self, id: &str) -> Result<Db> {
        if !self.list.iter().any(|p| p.id == id) {
            return Err(Error::NotFound);
        }
        let db = Db::open(&self.path(id))?;
        self.active = id.to_owned();
        self.save()?;
        Ok(db)
    }

    pub fn delete(&mut self, id: &str) -> Result<()> {
        if id == self.active {
            return Err(Error::Invalid("activeProfile".into()));
        }
        let i = self.list.iter().position(|p| p.id == id).ok_or(Error::NotFound)?;
        // Windows'ta süren bir yenileme dosyayı açık tutabilir. Silinemeyen profil listeden
        // de düşmesin; yoksa sonraki açılışta adsız olarak geri gelir.
        match std::fs::remove_file(self.path(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        for ext in ["db-wal", "db-shm"] {
            let _ = std::fs::remove_file(self.dir.join(format!("{id}.{ext}")));
        }
        self.list.remove(i);
        self.save()?;
        Ok(())
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Profiles::load(d.path(), "Kişisel").unwrap();
        assert_eq!((p.active.as_str(), p.list.len()), ("main", 1));
        drop(p.open_active().unwrap());
        let id = p.create(" İş ").unwrap();
        assert!(p.create("İş").is_err() && p.create(" ").is_err());
        assert!(p.delete("main").is_err());
        let db = p.switch(&id).unwrap();
        db.write().execute("INSERT INTO labels(name) VALUES('x')", []).unwrap();
        drop(db);
        let mut p = Profiles::load(d.path(), "Kişisel").unwrap();
        assert_eq!(p.active, id);
        let main = p.switch("main").unwrap();
        assert_eq!(main.read().query_row("SELECT count(*) FROM labels", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        // Aşağıda silinen profil bu olabilir; Windows açık dosyayı sildirmez.
        drop(main);
        // Bozuk liste dosyası veriyi görünmez yapmaz.
        std::fs::write(d.path().join("profiles.json"), "{bozuk").unwrap();
        let mut p = Profiles::load(d.path(), "Kişisel").unwrap();
        assert_eq!(p.list.len(), 2);
        assert_eq!(p.active, p.list[0].id);
        let other = p.list.iter().find(|x| x.id != p.active).unwrap().id.clone();
        p.delete(&other).unwrap();
        assert!(!d.path().join(format!("{other}.db")).exists());
        assert!(p.switch("../../etc").is_err());
    }
}
