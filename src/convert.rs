//! Turns sound, video and documents into other formats with what Windows and
//! Office already have. The original is only read, and nothing is overwritten:
//! results go into Downloads under a free name.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use windows::core::HSTRING;
use windows::Data::Pdf::PdfDocument;
use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile, VideoEncodingQuality};
use windows::Media::Transcoding::MediaTranscoder;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Storage::{CreationCollisionOption, StorageFile, StorageFolder};

use crate::store;

const SOUND: [&str; 6] = ["mp3", "m4a", "wav", "flac", "aac", "wma"];
const VIDEO: [&str; 6] = ["mp4", "mov", "mkv", "avi", "wmv", "m4v"];

/// What a file of this kind can become.
pub fn targets(path: &Path) -> &'static [&'static str] {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        e if VIDEO.contains(&e) => &["mp4 720p", "mp4 480p", "mp3", "m4a", "wav"],
        e if SOUND.contains(&e) => &["mp3", "m4a", "wav", "flac"],
        "docx" | "doc" | "rtf" | "odt" => &["pdf", "docx", "txt"],
        "txt" => &["pdf", "docx"],
        "xlsx" | "xls" | "csv" | "ods" => &["pdf", "csv", "xlsx"],
        "pptx" | "ppt" | "odp" => &["pdf"],
        // Not Word or text: Word stops to ask a question nobody can see.
        "pdf" => &["png pages"],
        _ => &[],
    }
}

pub fn convert(source: &Path, target: &str) -> Result<String, String> {
    if !source.is_file() {
        return Err("That file is no longer there.".into());
    }
    if !targets(source).contains(&target) {
        return Err("That file can't become that.".into());
    }
    let ext = source.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if SOUND.contains(&ext.as_str()) || VIDEO.contains(&ext.as_str()) {
        media(source, target).map_err(|_| "Windows can't convert this one. It may be protected or use a rare codec.".to_string())?
    } else if target == "png pages" {
        pages(source).map_err(|_| "This PDF can't be read. It may have a password.".to_string())
    } else {
        document(source, target)
    }
}

fn stem(source: &Path) -> String {
    source.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into())
}

fn downloads() -> PathBuf {
    store::home().join("Downloads")
}

fn media(source: &Path, target: &str) -> windows::core::Result<Result<String, String>> {
    let (kind, size) = target.split_once(' ').unwrap_or((target, ""));
    let profile = match kind {
        "mp4" if size == "480p" => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Wvga)?,
        "mp4" => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD720p)?,
        "mp3" => MediaEncodingProfile::CreateMp3(AudioEncodingQuality::High)?,
        "m4a" => MediaEncodingProfile::CreateM4a(AudioEncodingQuality::High)?,
        "flac" => MediaEncodingProfile::CreateFlac(AudioEncodingQuality::High)?,
        _ => MediaEncodingProfile::CreateWav(AudioEncodingQuality::High)?,
    };
    let from = StorageFile::GetFileFromPathAsync(&HSTRING::from(source.as_os_str()))?.get()?;
    let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(downloads().as_os_str()))?.get()?;
    let name = HSTRING::from(format!("{}.{kind}", stem(source)));
    let into = folder.CreateFileAsync(&name, CreationCollisionOption::GenerateUniqueName)?.get()?;
    let made = into.Name()?.to_string();
    let done = (|| {
        let ready = MediaTranscoder::new()?.PrepareFileTranscodeAsync(&from, &into, &profile)?.get()?;
        if !ready.CanTranscode()? {
            return Ok(false);
        }
        ready.TranscodeAsync()?.get()?;
        windows::core::Result::Ok(true)
    })();
    if !matches!(done, Ok(true)) {
        // Only the empty or half-written file made just above.
        let _ = std::fs::remove_file(downloads().join(&made));
        return Ok(Err("Windows can't convert this one.".into()));
    }
    Ok(Ok(made))
}

/// Every page of a PDF as a picture, in a folder of its own.
fn pages(source: &Path) -> windows::core::Result<String> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(source.as_os_str()))?.get()?;
    let pdf = PdfDocument::LoadFromFileAsync(&file)?.get()?;
    let name = format!("{} pages", stem(source));
    let folder = (1..100)
        .map(|n| downloads().join(if n == 1 { name.clone() } else { format!("{name} {n}") }))
        .find(|p| std::fs::create_dir(p).is_ok());
    let Some(folder) = folder else { return Ok("Nothing: too many copies already.".into()) };
    for i in 0..pdf.PageCount()?.min(200) {
        let stream = InMemoryRandomAccessStream::new()?;
        pdf.GetPage(i)?.RenderToStreamAsync(&stream)?.get()?;
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.get()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes)?;
        let _ = std::fs::write(folder.join(format!("page {:03}.png", i + 1)), bytes);
    }
    Ok(folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Word, Excel or PowerPoint does the work, hidden and with macros off. The
/// paths travel as variables, never as part of the script.
const OFFICE: &str = r#"
$ErrorActionPreference='Stop'
$in=$env:NIVI_IN; $out=$env:NIVI_OUT; $kind=$env:NIVI_KIND
$ext=[IO.Path]::GetExtension($in).ToLower()
if($ext -in '.pptx','.ppt','.odp'){
  $busy=[bool](Get-Process POWERPNT -ErrorAction SilentlyContinue)
  $app=New-Object -ComObject PowerPoint.Application; $app.AutomationSecurity=3
  try{ $d=$app.Presentations.Open($in,-1,0,0); $d.SaveAs($out,32); $d.Close() } finally { if(-not $busy){$app.Quit()} }
}elseif($ext -in '.xlsx','.xls','.csv','.ods'){
  $app=New-Object -ComObject Excel.Application; $app.DisplayAlerts=$false; $app.AutomationSecurity=3
  try{ $d=$app.Workbooks.Open($in,0,$true)
    if($kind -eq 'pdf'){ $d.ExportAsFixedFormat(0,$out) } elseif($kind -eq 'csv'){ $d.SaveAs($out,62) } else { $d.SaveAs($out,51) }
    $d.Close($false) } finally { $app.Quit() }
}else{
  $app=New-Object -ComObject Word.Application; $app.Visible=$false; $app.DisplayAlerts=0; $app.AutomationSecurity=3
  try{ $d=$app.Documents.Open($in,$false,$true,$false)
    $format=@{pdf=17;docx=16;txt=7}[$kind]; $d.SaveAs2($out,$format); $d.Saved=$true; $d.Close() } finally { $app.Quit() }
}
"#;

fn document(source: &Path, target: &str) -> Result<String, String> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let name = stem(source);
    let into = (1..100)
        .map(|n| downloads().join(if n == 1 { format!("{name}.{target}") } else { format!("{name} ({n}).{target}") }))
        .find(|p| !p.exists())
        .ok_or("Too many copies already.")?;
    let mut run = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", OFFICE])
        .env("NIVI_IN", source)
        .env("NIVI_OUT", &into)
        .env("NIVI_KIND", target)
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|_| "Office could not be started.")?;
    // A question hidden inside Office must not leave this waiting for ever.
    let started = Instant::now();
    let ok = loop {
        match run.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if started.elapsed() < Duration::from_secs(120) => std::thread::sleep(Duration::from_millis(300)),
            _ => {
                let _ = run.kill();
                return Err("Office did not answer. Open the file in Office once, then try again.".into());
            }
        }
    };
    if ok && into.exists() {
        Ok(into.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    } else {
        Err("Office could not convert it. Documents need Microsoft Office, set up and signed in.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run by hand with NIVI_SAMPLES naming a folder of sample files and
    /// USERPROFILE pointing somewhere with an empty Downloads.
    #[test]
    #[ignore]
    fn converts_the_samples() {
        let folder = PathBuf::from(std::env::var("NIVI_SAMPLES").unwrap());
        for (file, target) in [("sample.wav", "mp3"), ("sample.wav", "m4a"), ("sample.txt", "pdf"), ("sample.txt", "docx"), ("sample.csv", "xlsx"), ("sample.csv", "pdf")] {
            println!("{file} -> {target}: {:?}", convert(&folder.join(file), target));
        }
        let pdf = downloads().join("sample.pdf");
        for target in ["png pages"] {
            println!("sample.pdf -> {target}: {:?}", convert(&pdf, target));
        }
    }
}