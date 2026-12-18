use std::{ffi::{c_void,c_char,CStr},fs,io::{self,Write},path::{Path,PathBuf},ptr};
use jpeg_encoder::{Encoder,ColorType};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[repr(C)] struct HeifError { code:i32, subcode:i32, message:*const c_char }
extern "C" {
 fn heif_context_alloc()->*mut c_void;
 fn heif_context_free(p:*mut c_void);
 fn heif_context_read_from_memory_without_copy(p:*mut c_void,data:*const c_void,n:usize,opt:*const c_void)->HeifError;
 fn heif_context_get_primary_image_handle(p:*mut c_void,h:*mut *mut c_void)->HeifError;
 fn heif_image_handle_release(p:*mut c_void);
 fn heif_decode_image(h:*const c_void,img:*mut *mut c_void,cs:i32,ch:i32,opt:*const c_void)->HeifError;
 fn heif_image_release(p:*mut c_void);
 fn heif_image_get_width(p:*const c_void,ch:i32)->i32;
 fn heif_image_get_height(p:*const c_void,ch:i32)->i32;
 fn heif_image_get_plane_readonly(p:*const c_void,ch:i32,stride:*mut i32)->*const u8;
 fn heif_image_handle_get_list_of_metadata_block_IDs(h:*const c_void,filter:*const c_char,ids:*mut u32,count:i32)->i32;
 fn heif_image_handle_get_metadata_size(h:*const c_void,id:u32)->usize;
 fn heif_image_handle_get_metadata(h:*const c_void,id:u32,data:*mut c_void)->HeifError;
}
struct Owned(*mut c_void,unsafe extern "C" fn(*mut c_void));
impl Drop for Owned {fn drop(&mut self){if !self.0.is_null(){unsafe{(self.1)(self.0)}}}}
fn check(e:HeifError)->Result<()> {if e.code==0 {Ok(())}else{let msg=if e.message.is_null(){"Unknown HEIF error".into()}else{unsafe{CStr::from_ptr(e.message)}.to_string_lossy().into_owned()};Err(msg.into())}}
fn exif_payload(raw:&[u8])->Result<Vec<u8>> {
 let offset=u32::from_be_bytes(raw.get(..4).ok_or("Invalid EXIF offset")?.try_into()?) as usize;
 let mut t=raw.get(4usize.checked_add(offset).ok_or("EXIF overflow")?..).ok_or("Invalid EXIF offset")?.to_vec();
 let le=match t.get(..4){Some(b"II\x2a\x00")=>true,Some(b"MM\x00\x2a")=>false,_=>return Err("Invalid EXIF TIFF header".into())};
 let u16at=|b:&[u8],i:usize|->Result<u16>{let a=b.get(i..i+2).ok_or("Truncated EXIF")?.try_into()?;Ok(if le{u16::from_le_bytes(a)}else{u16::from_be_bytes(a)})};
 let u32at=|b:&[u8],i:usize|->Result<u32>{let a=b.get(i..i+4).ok_or("Truncated EXIF")?.try_into()?;Ok(if le{u32::from_le_bytes(a)}else{u32::from_be_bytes(a)})};
 let base=u32at(&t,4)? as usize; let count=u16at(&t,base)? as usize;
 for j in 0..count {let p=base+2+j*12; if u16at(&t,p)?==0x0112 && u16at(&t,p+2)?==3 && u32at(&t,p+4)?==1 {t.get_mut(p+8..p+10).ok_or("Truncated orientation")?.copy_from_slice(if le{&[1,0]}else{&[0,1]});}}
 // Detach the original thumbnail IFD: its orientation/encoding may no longer match.
 let next=base+2+count*12; t.get_mut(next..next+4).ok_or("Truncated IFD")?.fill(0);
 let mut out=b"Exif\0\0".to_vec();out.extend(t);if out.len()>65533{return Err("EXIF exceeds JPEG APP1 capacity".into())} Ok(out)
}
fn convert(src:&Path)->Result<(Vec<u8>,Option<String>)>{
 let data=fs::read(src)?;
 unsafe {
 let ctx=Owned(heif_context_alloc(),heif_context_free);if ctx.0.is_null(){return Err("Cannot allocate HEIF context".into())}
 check(heif_context_read_from_memory_without_copy(ctx.0,data.as_ptr().cast(),data.len(),ptr::null()))?;
 let mut h=Owned(ptr::null_mut(),heif_image_handle_release);check(heif_context_get_primary_image_handle(ctx.0,&mut h.0))?;
 let mut img=Owned(ptr::null_mut(),heif_image_release);check(heif_decode_image(h.0,&mut img.0,1,10,ptr::null()))?;
 let w=heif_image_get_width(img.0,10);let ht=heif_image_get_height(img.0,10);
 if w<=0||ht<=0||w>65535||ht>65535{return Err("Unsupported dimensions".into())}
 let row=w as usize*3;let size=row.checked_mul(ht as usize).ok_or("Image too large")?;if size>768*1024*1024{return Err("Image exceeds 768 MiB RGB limit".into())}
 let mut stride=0;let plane=heif_image_get_plane_readonly(img.0,10,&mut stride);if plane.is_null()||stride<row as i32{return Err("Invalid RGB plane".into())}
 let mut rgb=Vec::new();rgb.try_reserve_exact(size)?;for y in 0..ht as usize{rgb.extend_from_slice(std::slice::from_raw_parts(plane.add(y*stride as usize),row));}
 let mut jpeg=Vec::new();Encoder::new(&mut jpeg,95).encode(&rgb,w as u16,ht as u16,ColorType::Rgb)?;
 let mut id=0;let mut warning=None;
 if heif_image_handle_get_list_of_metadata_block_IDs(h.0,b"Exif\0".as_ptr().cast(),&mut id,1)>0 {
 let n=heif_image_handle_get_metadata_size(h.0,id);
 let payload=(||->Result<Vec<u8>>{if n>1024*1024{return Err("EXIF too large".into())}let mut raw=vec![0;n];check(heif_image_handle_get_metadata(h.0,id,raw.as_mut_ptr().cast()))?;exif_payload(&raw)})();
 match payload{Ok(p)=>{let mut segment=vec![0xff,0xe1];segment.extend(((p.len()+2) as u16).to_be_bytes());segment.extend(p);jpeg.splice(2..2,segment);},Err(e)=>warning=Some(format!("EXIF not preserved: {e}"))}
 }
 Ok((jpeg,warning))
 }
}
fn run()->Result<()> {
 let exe=std::env::current_exe()?;let root=exe.parent().ok_or("No executable directory")?;
 let mut files:Vec<PathBuf>=Vec::new();for entry in fs::read_dir(root)?{let e=entry?;if e.file_type()?.is_file()&&e.path().extension().and_then(|x|x.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("heic")){files.push(e.path());}}
 files.sort();println!("HEIC2JPEG v1.0.0\nFolder: {}\nFound: {} HEIC files",root.display(),files.len());if files.is_empty(){return Ok(())}
 let out=root.join("JPEG");fs::create_dir_all(&out)?;let(mut ok,mut skipped,mut errors,mut warnings)=(0,0,0,0);
 for (i,src) in files.iter().enumerate(){
 let mut name=src.file_stem().unwrap().to_os_string();name.push(".jpg");let dest=out.join(name);
 print!("[{}/{}] {} ... ",i+1,files.len(),src.file_name().unwrap().to_string_lossy());let _=io::stdout().flush();
 if dest.exists(){skipped+=1;println!("SKIPPED (exists)");continue}
 let result=(||->Result<Option<String>>{let (jpeg,warn)=convert(src)?;let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&dest)?;if let Err(e)=f.write_all(&jpeg).and_then(|_|f.sync_all()){drop(f);let _=fs::remove_file(&dest);return Err(e.into())}Ok(warn)})();
 match result{Ok(w)=>{ok+=1;if let Some(w)=w{warnings+=1;println!("OK - {w}")}else{println!("OK")}},Err(e)=>{errors+=1;println!("ERROR: {e}")}}
 }
 println!("\nConverted: {ok}\nSkipped: {skipped}\nErrors: {errors}\nEXIF warnings: {warnings}");Ok(())
}
fn main(){let result=run();if let Err(ref e)=result{eprintln!("Fatal error: {e}")}println!("Press Enter to exit.");let _=io::stdin().read_line(&mut String::new());if result.is_err(){std::process::exit(1)}}
