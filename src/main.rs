// luminosite-vive : touche luminosité tenue = pas plus grands.
// Les touches F5/F6 passent par « Video Bus », que le firmware répète environ toutes les
// 230 ms ; PowerDevil fait 5 % par appui, donc 5 s pour aller de 100 % à 0.
// On prend le Video Bus pour nous seuls et on le recopie sur un clavier virtuel ; à partir
// du 3e appui rapproché (moins de 500 ms), chaque appui en vaut PAS (3 par défaut).
// Deux petits appuis restent deux pas de 5 %. Si on s'arrête, le Video Bus est rendu.
// Sous 5 %, chaque appui fait 1 % : on envoie Maj + luminosité, le raccourci
// « de 1 % » de PowerDevil. Une touche tenue s'arrête d'abord à 5 % au lieu de sauter à 0.
//
//   luminosite-vive [PAS]

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const fn ioc(dir: u64, ty: u8, nr: u64, size: u64) -> u64 {
    (dir << 30) | (size << 16) | ((ty as u64) << 8) | nr
}
const W: u64 = 1;
const R: u64 = 2;
const EVIOCGNAME: u64 = ioc(R, b'E', 0x06, 256);
const EVIOCGBIT_KEY: u64 = ioc(R, b'E', 0x21, 96);
const EVIOCGRAB: u64 = ioc(W, b'E', 0x90, 4);
const UI_SET_EVBIT: u64 = ioc(W, b'U', 100, 4);
const UI_SET_KEYBIT: u64 = ioc(W, b'U', 101, 4);
const UI_DEV_SETUP: u64 = ioc(W, b'U', 3, 92);
const UI_DEV_CREATE: u64 = ioc(0, b'U', 1, 0);

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_BRIGHTNESSDOWN: u16 = 224;
const KEY_BRIGHTNESSUP: u16 = 225;
const PROCHE: Duration = Duration::from_millis(500);
// KWin met un moment à atteindre la valeur demandée : pendant ce temps, on se fie au niveau visé.
const TRANSITION: Duration = Duration::from_secs(1);
const SEUIL: i32 = 5;

#[repr(C)]
struct UinputSetup {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
    name: [u8; 80],
    ff_effects_max: u32,
}

const TAILLE: usize = 24;

fn ioctl<T>(f: &File, req: u64, arg: *mut T) -> i32 {
    unsafe { libc::ioctl(f.as_raw_fd(), req as libc::c_ulong, arg) }
}

fn video_bus() -> Option<File> {
    for e in fs::read_dir("/dev/input").ok()?.flatten() {
        if !e.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        let Ok(f) = File::open(e.path()) else { continue };
        let mut nom = [0u8; 256];
        ioctl(&f, EVIOCGNAME, nom.as_mut_ptr());
        if nom.split(|&b| b == 0).next() == Some(b"Video Bus") {
            return Some(f);
        }
    }
    None
}

fn clavier_virtuel(source: &File) -> std::io::Result<File> {
    let u = OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open("/dev/uinput")?;
    let mut bits = [0u8; 96];
    ioctl(source, EVIOCGBIT_KEY, bits.as_mut_ptr());
    ioctl(&u, UI_SET_EVBIT, EV_KEY as usize as *mut libc::c_void);
    for k in 0..bits.len() * 8 {
        if bits[k / 8] & (1 << (k % 8)) != 0 {
            ioctl(&u, UI_SET_KEYBIT, k as *mut libc::c_void);
        }
    }
    ioctl(&u, UI_SET_KEYBIT, KEY_LEFTSHIFT as usize as *mut libc::c_void);
    let mut s = UinputSetup { bustype: 0x19, vendor: 0, product: 6, version: 0, name: [0; 80], ff_effects_max: 0 };
    let nom = b"Video Bus (luminosite-vive)";
    s.name[..nom.len()].copy_from_slice(nom);
    if ioctl(&u, UI_DEV_SETUP, &mut s) < 0 || ioctl(&u, UI_DEV_CREATE, std::ptr::null_mut::<u8>()) < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(u)
}

fn evenement(t: u16, c: u16, v: i32) -> [u8; TAILLE] {
    let mut b = [0u8; TAILLE];
    b[16..18].copy_from_slice(&t.to_ne_bytes());
    b[18..20].copy_from_slice(&c.to_ne_bytes());
    b[20..24].copy_from_slice(&v.to_ne_bytes());
    b
}

fn retroeclairage() -> Option<PathBuf> {
    fs::read_dir("/sys/class/backlight").ok()?.flatten().map(|e| e.path()).next()
}

fn niveau_lu(ecran: &Option<PathBuf>) -> Option<i32> {
    let lire = |n: &str| fs::read_to_string(ecran.as_ref()?.join(n)).ok()?.trim().parse::<f64>().ok();
    let max = lire("max_brightness")?;
    Some((lire("brightness")? * 100.0 / max).round() as i32)
}

#[derive(Debug, PartialEq)]
enum Geste {
    Pas(u32),
    Petit,
}

// Rend le geste à faire et le niveau où il mène (PowerDevil s'arrête aux multiples de 5).
fn decider(niveau: i32, haut: bool, pas: u32) -> (Geste, i32) {
    if haut && niveau < SEUIL {
        (Geste::Petit, niveau + 1)
    } else if haut {
        (Geste::Pas(pas), ((niveau / 5 + pas as i32) * 5).min(100))
    } else if niveau <= SEUIL {
        (Geste::Petit, (niveau - 1).max(0))
    } else {
        let crans = (niveau + 4) / 5;
        let n = (pas as i32).min(crans - 1);
        (Geste::Pas(n as u32), (crans - n) * 5)
    }
}

struct Touche {
    pas: u32,
    dernier: Option<(u16, Instant)>,
    suite: u32,
    vise: i32,
}

impl Touche {
    fn appui(&mut self, code: u16, quand: Instant, lu: Option<i32>) -> Geste {
        let ecart = self.dernier.map(|(k, d)| (k == code, quand - d));
        self.suite = match ecart {
            Some((true, e)) if e < PROCHE => self.suite + 1,
            _ => 0,
        };
        self.dernier = Some((code, quand));
        let pas = if self.suite >= 2 { self.pas } else { 1 };
        let Some(lu) = lu else { return Geste::Pas(pas) };
        let niveau = match ecart {
            Some((_, e)) if e < TRANSITION => self.vise,
            _ => lu,
        };
        let (geste, vise) = decider(niveau, code == KEY_BRIGHTNESSUP, pas);
        self.vise = vise;
        geste
    }
}

fn frappes(geste: &Geste, code: u16) -> Vec<(u16, i32)> {
    match geste {
        Geste::Pas(n) => (0..*n).flat_map(|_| [(code, 1), (code, 0)]).collect(),
        Geste::Petit => vec![(KEY_LEFTSHIFT, 1), (code, 1), (code, 0), (KEY_LEFTSHIFT, 0)],
    }
}

fn envoyer(u: &mut File, touches: &[(u16, i32)]) -> std::io::Result<()> {
    for &(c, v) in touches {
        u.write_all(&evenement(EV_KEY, c, v))?;
        u.write_all(&evenement(EV_SYN, 0, 0))?;
    }
    Ok(())
}

fn main() {
    let pas: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(3).max(1);
    let Some(mut bus) = video_bus() else {
        eprintln!("pas de Video Bus dans /dev/input");
        std::process::exit(1);
    };
    let mut u = match clavier_virtuel(&bus) {
        Ok(u) => u,
        Err(e) => {
            eprintln!("clavier virtuel : {e}");
            std::process::exit(1);
        }
    };
    std::thread::sleep(Duration::from_millis(300));
    if ioctl(&bus, EVIOCGRAB, 1usize as *mut libc::c_void) < 0 {
        eprintln!("Video Bus déjà pris : {}", std::io::Error::last_os_error());
        std::process::exit(1);
    }
    println!("prêt : {pas} pas par appui quand la touche est tenue");

    let ecran = retroeclairage();
    let mut touche = Touche { pas, dernier: None, suite: 0, vise: 0 };
    let mut b = [0u8; TAILLE * 16];
    loop {
        let n = match bus.read(&mut b) {
            Ok(n) if n > 0 => n,
            r => {
                eprintln!("lecture du Video Bus : {r:?}");
                std::process::exit(1);
            }
        };
        for ev in b[..n].chunks_exact(TAILLE) {
            let t = u16::from_ne_bytes([ev[16], ev[17]]);
            let c = u16::from_ne_bytes([ev[18], ev[19]]);
            let v = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
            if t == EV_KEY && (c == KEY_BRIGHTNESSDOWN || c == KEY_BRIGHTNESSUP) {
                if v == 1 {
                    let geste = touche.appui(c, Instant::now(), niveau_lu(&ecran));
                    if let Err(e) = envoyer(&mut u, &frappes(&geste, c)) {
                        eprintln!("écriture : {e}");
                    }
                }
                continue;
            }
            if let Err(e) = u.write_all(ev) {
                eprintln!("écriture : {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descente(depart: i32, code: u16, ms: u64, fois: usize) -> Vec<i32> {
        let mut t = Touche { pas: 3, dernier: None, suite: 0, vise: 0 };
        let mut quand = Instant::now();
        (0..fois)
            .map(|_| {
                quand += Duration::from_millis(ms);
                let lu = if t.dernier.is_none() { depart } else { t.vise };
                t.appui(code, quand, Some(lu));
                t.vise
            })
            .collect()
    }

    #[test]
    fn un_par_un_sous_cinq() {
        assert_eq!(descente(10, KEY_BRIGHTNESSDOWN, 2000, 7), [5, 4, 3, 2, 1, 0, 0]);
        assert_eq!(descente(0, KEY_BRIGHTNESSUP, 2000, 7), [1, 2, 3, 4, 5, 10, 15]);
        assert_eq!(descente(3, KEY_BRIGHTNESSUP, 230, 3), [4, 5, 20]);
    }

    #[test]
    fn au_dessus_rien_ne_change() {
        assert_eq!(descente(100, KEY_BRIGHTNESSDOWN, 2000, 3), [95, 90, 85]);
        assert_eq!(descente(50, KEY_BRIGHTNESSUP, 230, 4), [55, 60, 75, 90]);
        assert_eq!(decider(52, false, 1), (Geste::Pas(1), 50));
        assert_eq!(decider(52, true, 1), (Geste::Pas(1), 55));
    }

    #[test]
    fn tenue_ne_saute_pas_cinq() {
        assert_eq!(descente(50, KEY_BRIGHTNESSDOWN, 230, 8), [45, 40, 25, 10, 5, 4, 3, 2]);
    }

    #[test]
    fn transition_en_cours() {
        let mut t = Touche { pas: 3, dernier: None, suite: 0, vise: 0 };
        let q = Instant::now();
        assert_eq!(t.appui(KEY_BRIGHTNESSDOWN, q, Some(10)), Geste::Pas(1));
        assert_eq!(t.appui(KEY_BRIGHTNESSDOWN, q + Duration::from_millis(200), Some(9)), Geste::Petit);
        assert_eq!(t.vise, 4);
    }

    #[test]
    fn maj_autour_du_petit_pas() {
        assert_eq!(frappes(&Geste::Petit, 224), [(42, 1), (224, 1), (224, 0), (42, 0)]);
        assert_eq!(frappes(&Geste::Pas(2), 225), [(225, 1), (225, 0), (225, 1), (225, 0)]);
    }
}
