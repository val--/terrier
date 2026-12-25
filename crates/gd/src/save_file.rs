//! A saved game on disk: one line for the views (`Header`), then the sim's own save
//! (`Sim::save_json`, a single line of JSON with its own format number).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use terrier_sim::{Pos, Sim};

/// The first word and the version of the header line.
const MAGIC: &str = "terrier-game 1";

/// What the views need beside the sim to show a game again as it was left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The cell the camera looked at, on the level shown.
    pub look: Pos,
    /// The ground over each column as the game began (`TerrierSim::grounds`): the world as saved
    /// has been dug since.
    pub grounds: Vec<i32>,
}

/// The file kept beside `path` with the save before the last one.
pub fn backup(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    name.into()
}

/// Writes the game to `path`. The save there becomes its `backup`, and is only touched once the
/// new one is whole on the disk: whenever the game is cut off, one of the two can be read.
pub fn write(path: &Path, header: &Header, sim: &Sim) -> io::Result<()> {
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let new = PathBuf::from(new);
    fs::write(&new, to_text(header, sim))?;
    if path.exists() {
        fs::rename(path, backup(path))?;
    }
    fs::rename(&new, path)
}

/// The game saved at `path`, or why it cannot be read.
pub fn read(path: &Path) -> Result<(Header, Sim), String> {
    from_text(&fs::read_to_string(path).map_err(|e| e.to_string())?)
}

fn to_text(header: &Header, sim: &Sim) -> String {
    let Pos { x, y, z } = header.look;
    let grounds: Vec<String> = header.grounds.iter().map(i32::to_string).collect();
    format!(
        "{MAGIC} {x} {y} {z} {}\n{}\n",
        grounds.join(" "),
        sim.save_json()
    )
}

fn from_text(text: &str) -> Result<(Header, Sim), String> {
    let (first, json) = text.split_once('\n').ok_or("not a saved game")?;
    let numbers = first.strip_prefix(MAGIC).ok_or("not a saved game")?;
    let numbers: Vec<i32> = (numbers.split_whitespace())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|e| format!("its first line is damaged: {e}"))?;
    let [x, y, z, grounds @ ..] = numbers.as_slice() else {
        return Err("its first line is cut short".into());
    };
    let sim = Sim::load_json(json).map_err(|e| e.to_string())?;
    let size = sim.world().size();
    if grounds.len() != (size.x * size.z) as usize {
        return Err("its first line does not fit its world".into());
    }
    let header = Header {
        look: Pos::new(*x, *y, *z),
        grounds: grounds.to_vec(),
    };
    Ok((header, sim))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> (Header, Sim) {
        let mut sim = Sim::new(7);
        for _ in 0..200 {
            sim.tick();
        }
        let size = sim.world().size();
        let header = Header {
            look: Pos::new(3, -1, 5),
            grounds: (0..size.x * size.z).collect(),
        };
        (header, sim)
    }

    #[test]
    fn a_saved_game_reads_back_the_same_and_plays_on_the_same() {
        let (header, mut sim) = game();
        let (read, mut again) = from_text(&to_text(&header, &sim)).unwrap();
        assert_eq!(read, header);
        for _ in 0..200 {
            sim.tick();
            again.tick();
        }
        assert_eq!(sim.save_json(), again.save_json());
    }

    #[test]
    fn a_cut_or_foreign_file_is_refused() {
        let (header, sim) = game();
        let text = to_text(&header, &sim);
        for bad in ["", "hello\nthere", &text[..200], &text[..text.len() / 2]] {
            assert!(from_text(bad).is_err());
        }
        let short = Header {
            grounds: vec![1, 2],
            ..header
        };
        assert!(from_text(&to_text(&short, &sim)).is_err());
    }

    #[test]
    fn saving_again_keeps_the_save_before() {
        let dir = std::env::temp_dir().join(format!("terrier-save-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("game.save");
        let (header, mut sim) = game();
        write(&path, &header, &sim).unwrap();
        let first = sim.tick_count();
        sim.tick();
        write(&path, &header, &sim).unwrap();
        assert_eq!(read(&path).unwrap().1.tick_count(), first + 1);
        assert_eq!(read(&backup(&path)).unwrap().1.tick_count(), first);
        fs::remove_dir_all(&dir).unwrap();
    }
}
