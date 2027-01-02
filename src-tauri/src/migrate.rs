//! Migrasi data sekali jalan saat identifier berubah ke
//! `id.museroom.app` (1.2.0): folder data lama disalin (bukan
//! dipindah) ke folder baru, folder lama utuh sebagai cadangan sampai
//! Kukuh sendiri menghapusnya. Tanpa migrasi ini akun/sesi/grup/profil
//! hilang dari pandangan aplikasi. Rahasia tersegel DPAPI tetap terbaca
//! karena segelnya per-pengguna Windows, bukan per-folder.

use std::fs;
use std::path::Path;

/// Folder data versi sebelum 1.2.0 (identifier lama). Satu-satunya
/// rujukan nama lama yang sengaja dipertahankan di kode.
pub const LEGACY_DATA_DIR: &str = "id.noobicore.musecore";
const MARKER: &str = ".migrasi-1.2.0-selesai";
/// Warisan yang tidak ikut disalin: kunci/hostkey lama, runtime tunnel,
/// undo cadangan lama, dan simpanan VPN impor yang diserap terpisah.
const SKIP: [&str; 6] = [
    "known_hosts",
    "keys",
    "vpn-runtime",
    "vps-askpass",
    "backup-undo",
    MARKER,
];

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<usize> {
    let mut copied = 0usize;
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if SKIP.contains(&name.as_str()) {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        if from.is_dir() {
            copied += copy_tree(&from, &to)?;
        } else if from.is_file() && !to.exists() {
            // Berkas yang terkunci proses lain (mis. WebView2 lama masih
            // jalan) dilewati, bukan menggagalkan seluruh migrasi.
            if fs::copy(&from, &to).is_ok() {
                copied += 1;
            }
        }
    }
    Ok(copied)
}

/// Salin data lama ke `data_dir` bila folder baru belum punya data dan
/// migrasi belum pernah jalan. Kembalikan jumlah berkas tersalin.
/// Folder lama tidak pernah dihapus/diubah.
pub fn migrate_legacy_data(data_dir: &Path) -> usize {
    let marker = data_dir.join(MARKER);
    if marker.exists() {
        return 0;
    }
    let _ = fs::create_dir_all(data_dir);
    // Folder baru sudah berisi data (pasang bersih / sudah dipakai):
    // jangan timpa apa pun, cukup tandai migrasi tidak diperlukan.
    if data_dir.join("accounts.json").exists() {
        let _ = fs::write(&marker, "data baru sudah ada\n");
        return 0;
    }
    let Some(parent) = data_dir.parent() else {
        return 0;
    };
    let legacy = parent.join(LEGACY_DATA_DIR);
    if !legacy.is_dir() || legacy == data_dir {
        let _ = fs::write(&marker, "tidak ada data lama\n");
        return 0;
    }
    match copy_tree(&legacy, data_dir) {
        Ok(copied) => {
            let _ = fs::write(
                &marker,
                format!("disalin {copied} berkas dari folder data lama\n"),
            );
            eprintln!("[museroom] migrasi data lama: {copied} berkas disalin");
            copied
        }
        Err(err) => {
            // Tanpa marker: percobaan berikutnya saat aplikasi dibuka lagi
            // menyalin sisanya (berkas yang sudah ada tidak ditimpa).
            eprintln!("[museroom] migrasi data lama belum tuntas: {err}");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("museroom-migrate-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_legacy_once_and_keeps_original() {
        let root = temp_dir("copy");
        let legacy = root.join(LEGACY_DATA_DIR);
        fs::create_dir_all(legacy.join("sessions").join("muse-a1")).unwrap();
        fs::write(legacy.join("accounts.json"), "[]").unwrap();
        fs::write(legacy.join("vps.json"), "{}").unwrap();
        fs::write(legacy.join("known_hosts"), "host key").unwrap();
        fs::write(legacy.join("sessions").join("muse-a1").join("Cookies"), "x").unwrap();

        let data = root.join("id.museroom.app");
        let copied = migrate_legacy_data(&data);
        assert_eq!(copied, 3);
        assert!(data.join("accounts.json").exists());
        assert!(data.join("sessions").join("muse-a1").join("Cookies").exists());
        assert!(!data.join("known_hosts").exists(), "warisan tidak ikut");
        // Folder lama utuh sebagai cadangan.
        assert!(legacy.join("accounts.json").exists());
        // Sekali jalan: panggilan kedua tidak menyalin lagi.
        fs::write(legacy.join("settings.json"), "{}").unwrap();
        assert_eq!(migrate_legacy_data(&data), 0);
        assert!(!data.join("settings.json").exists());
    }

    #[test]
    fn never_overwrites_existing_new_data() {
        let root = temp_dir("keep");
        let legacy = root.join(LEGACY_DATA_DIR);
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("accounts.json"), "[\"lama\"]").unwrap();
        let data = root.join("id.museroom.app");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("accounts.json"), "[\"baru\"]").unwrap();
        assert_eq!(migrate_legacy_data(&data), 0);
        assert_eq!(fs::read_to_string(data.join("accounts.json")).unwrap(), "[\"baru\"]");
    }
}
