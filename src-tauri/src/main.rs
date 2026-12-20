#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use base64::Engine;
use tauri::{Emitter,Manager,PhysicalPosition,PhysicalSize};
use std::sync::atomic::{AtomicBool,Ordering};
use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType,Picture,PictureType};
use lofty::prelude::*;
use lofty::tag::{ItemKey, Tag};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}, sync::{mpsc, Mutex}, time::Duration};
use walkdir::WalkDir;

const EXTS: &[&str] = &["mp3","flac","wav","m4a","aac","mp4","ogg","oga","opus","aiff","aif","ape","wv"];

#[derive(Serialize, Deserialize, Clone, Default)]
struct Tags { title:String, artist:String, album:String, year:String, genre:String, track:String, composer:String }

#[derive(Serialize)]
struct Item { path:String, file:String, tags:Tags, dur:u64, info:String }

#[derive(Deserialize)]
struct SaveReq { path:String, tags:Tags, #[serde(default)] cover_op:String, #[serde(default)] cover:Option<String> }

fn read(p:&Path)->Result<Item,String>{
    let tf=lofty::read_from_path(p).map_err(|e|e.to_string())?;
    let pr=tf.properties();
    let t=tf.primary_tag().or_else(||tf.first_tag());
    let g=|f:fn(&Tag)->Option<std::borrow::Cow<'_,str>>|t.and_then(f).map(|s|s.to_string()).unwrap_or_default();
    let tags=Tags{
        title:g(|t|t.title()), artist:g(|t|t.artist()), album:g(|t|t.album()), genre:g(|t|t.genre()),
        year:t.and_then(|t|t.year()).map(|y|y.to_string()).unwrap_or_default(),
        track:t.and_then(|t|t.track()).map(|n|format!("{:02}",n)).unwrap_or_default(),
        composer:t.and_then(|t|t.get_string(&ItemKey::Composer)).unwrap_or("").to_string(),
    };
    let kind=t.map(|t|format!("{:?}",t.tag_type())).unwrap_or("No tag".into());
    let info=format!("{} · {} kbps · {:.1} kHz",kind,pr.audio_bitrate().unwrap_or(0),pr.sample_rate().unwrap_or(0) as f32/1000.0);
    let file=p.file_name().unwrap().to_string_lossy().to_string();
    let mut tags=tags; if tags.title.is_empty(){tags.title=p.file_stem().unwrap().to_string_lossy().to_string()}
    Ok(Item{path:p.to_string_lossy().into(),file,tags,dur:pr.duration().as_secs(),info})
}

#[tauri::command]
fn scan(paths:Vec<String>)->Vec<Item>{
    let mut out=vec![];
    for root in paths{
        for e in WalkDir::new(&root).into_iter().filter_map(Result::ok).filter(|e|e.file_type().is_file()){
            let ok=e.path().extension().and_then(|x|x.to_str()).map(|x|EXTS.contains(&x.to_lowercase().as_str())).unwrap_or(false);
            if ok{ if let Ok(i)=read(e.path()){out.push(i)} }
        }
    }
    out.sort_by(|a,b|(a.tags.track.parse::<u32>().unwrap_or(999),a.file.to_lowercase()).cmp(&(b.tags.track.parse::<u32>().unwrap_or(999),b.file.to_lowercase())));
    out
}

fn write(r:&SaveReq)->Result<(),String>{
    let src=PathBuf::from(&r.path);
    let ext=src.extension().and_then(|x|x.to_str()).unwrap_or("bin");
    let tmp=src.with_extension(format!("tagwave.{ext}"));
    fs::copy(&src,&tmp).map_err(|e|e.to_string())?;
    let res=(||{
        let mut tf=lofty::read_from_path(&tmp).map_err(|e|e.to_string())?;
        if tf.primary_tag().is_none(){ let k=tf.primary_tag_type(); tf.insert_tag(Tag::new(k)); }
        let t=tf.primary_tag_mut().ok_or("This format has no editable tag")?;
        let x=&r.tags;
        if x.title.is_empty(){t.remove_title()}else{t.set_title(x.title.clone())}
        if x.artist.is_empty(){t.remove_artist()}else{t.set_artist(x.artist.clone())}
        if x.album.is_empty(){t.remove_album()}else{t.set_album(x.album.clone())}
        if x.genre.is_empty(){t.remove_genre()}else{t.set_genre(x.genre.clone())}
        match x.year.parse::<u32>(){Ok(y)=>t.set_year(y),Err(_)=>t.remove_year()}
        match x.track.split('/').next().unwrap_or("").parse::<u32>(){Ok(n)=>t.set_track(n),Err(_)=>t.remove_track()}
        if x.composer.is_empty(){t.remove_key(&ItemKey::Composer)}else{t.insert_text(ItemKey::Composer,x.composer.clone());}
        match r.cover_op.as_str(){
            "remove"=>{t.remove_picture_type(PictureType::CoverFront);}
            "set"=>if let Some(d)=&r.cover{
                let (m,b)=d.split_once(',').ok_or("Invalid image data")?;
                let bytes=base64::engine::general_purpose::STANDARD.decode(b).map_err(|e|e.to_string())?;
                let mime=if m.contains("png"){MimeType::Png}else{MimeType::Jpeg};
                t.remove_picture_type(PictureType::CoverFront);
                t.push_picture(Picture::new_unchecked(PictureType::CoverFront,Some(mime),None,bytes));
            },
            _=>{}
        }
        tf.save_to_path(&tmp,WriteOptions::default()).map_err(|e|e.to_string())
    })();
    match res{
        Ok(())=>fs::rename(&tmp,&src).map_err(|e|e.to_string()),
        Err(e)=>{let _=fs::remove_file(&tmp);Err(e)}
    }
}

#[tauri::command]
fn save(items:Vec<SaveReq>)->Vec<String>{
    items.iter().filter_map(|r|write(r).err().map(|e|format!("{}: {}",r.path,e))).collect()
}

#[tauri::command]
fn cover(path:String)->Option<String>{
    let tf=lofty::read_from_path(&path).ok()?;
    let t=tf.primary_tag().or_else(||tf.first_tag())?;
    let p=t.pictures().iter().find(|p|p.pic_type()==PictureType::CoverFront).or_else(||t.pictures().first())?;
    let mime=p.mime_type().map(|m|m.as_str().to_string()).unwrap_or("image/jpeg".into());
    Some(format!("data:{};base64,{}",mime,base64::engine::general_purpose::STANDARD.encode(p.data())))
}

#[derive(Serialize)] struct Place{name:String,path:String,kind:String}
#[derive(Serialize)] struct Entry{name:String,path:String,dir:bool,size:u64,kind:String}

#[tauri::command]
fn places()->Vec<Place>{
    let mut v=vec![];
    let home=std::env::var("USERPROFILE").or_else(|_|std::env::var("HOME")).unwrap_or_default();
    if !home.is_empty(){
        v.push(Place{name:"Home".into(),path:home.clone(),kind:"home".into()});
        for (n,k) in [("Music","music"),("Desktop","desk"),("Downloads","dl"),("Pictures","pic")]{
            let p=Path::new(&home).join(n);
            if p.is_dir(){v.push(Place{name:n.into(),path:p.to_string_lossy().into(),kind:k.into()})}
        }
    }
    #[cfg(windows)]
    for l in b'C'..=b'Z'{
        let p=format!("{}:\\",l as char);
        if Path::new(&p).exists(){v.push(Place{name:format!("Drive {}:",l as char),path:p,kind:"drive".into()})}
    }
    #[cfg(target_os="macos")]
    if let Ok(rd)=fs::read_dir("/Volumes"){
        for e in rd.flatten(){v.push(Place{name:e.file_name().to_string_lossy().into(),path:e.path().to_string_lossy().into(),kind:"drive".into()})}
    }
    v
}

#[tauri::command]
async fn list_dir(path:String)->Result<Vec<Entry>,String>{
    let mut v=vec![];
    for e in fs::read_dir(&path).map_err(|e|e.to_string())?.flatten(){
        let Ok(md)=e.metadata() else{continue};
        let name=e.file_name().to_string_lossy().to_string();
        if name.starts_with('.'){continue}
        let p=e.path();
        let ext=p.extension().and_then(|x|x.to_str()).unwrap_or("").to_lowercase();
        let kind=if md.is_dir(){"folder"}else if EXTS.contains(&ext.as_str()){"audio"}else if ["jpg","jpeg","png"].contains(&ext.as_str()){"image"}else{continue};
        v.push(Entry{name,path:p.to_string_lossy().into(),dir:md.is_dir(),size:md.len(),kind:kind.into()});
    }
    v.sort_by(|a,b|(!a.dir,a.name.to_lowercase()).cmp(&(!b.dir,b.name.to_lowercase())));
    Ok(v)
}

#[tauri::command]
async fn thumb(path:String)->Option<String>{
    let img=image::open(&path).ok()?.thumbnail(96,96);
    let mut buf=std::io::Cursor::new(Vec::new());
    image::DynamicImage::from(img.to_rgb8()).write_to(&mut buf,image::ImageFormat::Jpeg).ok()?;
    Some(format!("data:image/jpeg;base64,{}",base64::engine::general_purpose::STANDARD.encode(buf.into_inner())))
}

#[tauri::command]
async fn read_image(path:String)->Result<String,String>{
    let b=fs::read(&path).map_err(|e|e.to_string())?;
    let m=if path.to_lowercase().ends_with("png"){"image/png"}else{"image/jpeg"};
    Ok(format!("data:{};base64,{}",m,base64::engine::general_purpose::STANDARD.encode(b)))
}

#[tauri::command]
fn slide(win:tauri::WebviewWindow,dx:i32,ms:u64)->Result<(),String>{
    let pos=win.outer_position().map_err(|e|e.to_string())?;
    let size=win.outer_size().map_err(|e|e.to_string())?;
    let (x0,y,w0,hh)=(pos.x,pos.y,size.width as i32,size.height as i32);
    let (x1,w1)=(x0-dx,w0+dx);
    #[cfg(windows)]
    let hwnd=win.hwnd().map_err(|e|e.to_string())?.0 as isize;
    std::thread::spawn(move||{
        let steps:u64=if ms==0{1}else{14};
        for i in 1..=steps{
            let t=i as f32/steps as f32;
            let e=1.0-(1.0-t).powi(3);
            let x=x0+((x1-x0) as f32*e) as i32;
            let w=w0+((w1-w0) as f32*e) as i32;
            #[cfg(windows)]
            unsafe{
                use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos,SWP_NOACTIVATE,SWP_NOZORDER};
                SetWindowPos(hwnd as *mut core::ffi::c_void,std::ptr::null_mut(),x,y,w,hh,SWP_NOZORDER|SWP_NOACTIVATE);
            }
            #[cfg(not(windows))]
            {
                let _=win.set_size(tauri::PhysicalSize::new(w as u32,hh as u32));
                let _=win.set_position(tauri::PhysicalPosition::new(x,y));
            }
            std::thread::sleep(Duration::from_millis(ms/steps));
        }
    });
    Ok(())
}

struct PanelOpen(AtomicBool);
const PANEL_W:f64=244.0;
const PAD:f64=0.0;

fn dock(app:&tauri::AppHandle){
    let (Some(m),Some(p))=(app.get_webview_window("main"),app.get_webview_window("panel")) else{return};
    let sc=m.scale_factor().unwrap_or(1.0);
    let (Ok(pos),Ok(sz))=(m.outer_position(),m.outer_size()) else{return};
    let pw=(PANEL_W*sc) as u32;
    let _=p.set_size(PhysicalSize::new(pw,sz.height));
    let _=p.set_position(PhysicalPosition::new(pos.x-pw as i32+(PAD*sc) as i32,pos.y));
}

#[tauri::command]
fn panel_show(open:bool,app:tauri::AppHandle,st:tauri::State<PanelOpen>){
    st.0.store(open,Ordering::SeqCst);
    let Some(p)=app.get_webview_window("panel") else{return};
    if open{
        dock(&app);
        let _=p.show();
        let _=app.emit_to("panel","panel-anim","in");
        if let Some(m)=app.get_webview_window("main"){let _=m.set_focus();}
    }else{
        let _=app.emit_to("panel","panel-anim","out");
        let a=app.clone();
        std::thread::spawn(move||{
            std::thread::sleep(Duration::from_millis(240));
            if !a.state::<PanelOpen>().0.load(Ordering::SeqCst){
                if let Some(p)=a.get_webview_window("panel"){let _=p.hide();}
            }
        });
    }
}

enum Cmd{Play(String,u64),Stop}
struct Audio(Mutex<mpsc::Sender<Cmd>>);

#[tauri::command]
fn play(path:String,pos:u64,a:tauri::State<Audio>){let _=a.0.lock().unwrap().send(Cmd::Play(path,pos));}
#[tauri::command]
fn stop(a:tauri::State<Audio>){let _=a.0.lock().unwrap().send(Cmd::Stop);}

fn audio_thread(rx:mpsc::Receiver<Cmd>){
    use rodio::{Decoder,OutputStream,Sink,Source};
    let Ok((_stream,h))=OutputStream::try_default() else{return};
    let mut sink:Option<Sink>=None;
    while let Ok(c)=rx.recv(){
        if let Some(s)=sink.take(){s.stop()}
        if let Cmd::Play(p,pos)=c{
            if let Ok(f)=fs::File::open(&p){
                if let (Ok(d),Ok(s))=(Decoder::new(std::io::BufReader::new(f)),Sink::try_new(&h)){
                    s.append(d.skip_duration(Duration::from_secs(pos)));
                    sink=Some(s);
                }
            }
        }
    }
}

fn main(){
    let (tx,rx)=mpsc::channel();
    std::thread::spawn(move||audio_thread(rx));
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app,_args,_cwd|{
            if let Some(w)=app.get_webview_window("main"){
                let _=w.unminimize();
                let _=w.show();
                let _=w.set_focus();
            }
            if app.state::<PanelOpen>().0.load(Ordering::SeqCst){
                dock(app);
                if let Some(p)=app.get_webview_window("panel"){let _=p.show();let _=p.set_focus();}
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(Audio(Mutex::new(tx)))
        .manage(PanelOpen(AtomicBool::new(false)))
        .on_window_event(|window,event|{
            if window.label()!="main"{return}
            match event{
                tauri::WindowEvent::Moved(_)|tauri::WindowEvent::Resized(_)=>{
                    let app=window.app_handle();
                    if app.state::<PanelOpen>().0.load(Ordering::SeqCst){
                        if let Some(p)=app.get_webview_window("panel"){
                            if window.is_minimized().unwrap_or(false){let _=p.hide();}
                            else{
                                dock(app);
                                if !p.is_visible().unwrap_or(true){let _=p.show();}
                            }
                        }
                    }
                }
                tauri::WindowEvent::Focused(true)=>{
                    let app=window.app_handle();
                    if app.state::<PanelOpen>().0.load(Ordering::SeqCst){dock(app);if let Some(p)=app.get_webview_window("panel"){let _=p.show();}}
                }
                tauri::WindowEvent::CloseRequested{..}=>{window.app_handle().exit(0);}
                _=>{}
            }
        })
        .invoke_handler(tauri::generate_handler![scan,save,cover,play,stop,slide,panel_show,places,list_dir,thumb,read_image])
        .run(tauri::generate_context!())
        .expect("error while running Tagwave");
}
