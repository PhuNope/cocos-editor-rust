//! One explicit editor audition. WinMM owns no project paths. Keep the PCM
//! buffer alive until Stop completes, and stop on hide/window loss or runtime.
use std::time::{Duration,Instant};
#[derive(Default)]
pub(crate) struct Audition{#[cfg(windows)]data:Option<Box<[u16]>>,deadline:Option<Instant>,failed:bool}
#[cfg(windows)]
#[link(name="winmm")]
unsafe extern "system"{fn PlaySoundW(psz_sound:*const u16,hmod:*mut std::ffi::c_void,flags:u32)->i32;}
impl Audition{
    pub fn playing(&self)->bool{self.deadline.is_some()}
    pub fn tick(&mut self){if self.deadline.is_some_and(|d|Instant::now()>=d){self.stop();}}
    pub fn play(&mut self,bytes:&[u8],offset:f64)->Result<(),String>{
        self.stop();
        if self.failed{return Err("Audio device Stop unconfirmed; restart Editor before further audition".into())}
        let clip=crate::domain::audio_mixer::Wav::parse(bytes)?;let data=clip.trimmed(offset,30.)?;
        #[cfg(windows)]{
            let duration=crate::domain::audio_mixer::Wav::parse(&data)?.duration();
            let words=data.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>().into_boxed_slice();
            // SND_ASYNC | SND_NODEFAULT | SND_MEMORY; no hidden loop or filename.
            if unsafe{PlaySoundW(words.as_ptr(),std::ptr::null_mut(),1|2|4)}==0{return Err("Windows audio audition unavailable".into())}
            self.data=Some(words);self.deadline=Some(Instant::now()+Duration::from_secs_f64(duration));Ok(())
        }
        #[cfg(not(windows))]{let _=data;Err("Standalone clip audition is Windows-only".into())}
    }
    pub fn stop(&mut self){
        #[cfg(windows)]if let Some(words)=self.data.take(){
            if unsafe{PlaySoundW(std::ptr::null(),std::ptr::null_mut(),0)}==0{
                // On unexpected device failure, retain memory rather than
                // permit an asynchronous device to read a freed buffer.
                self.failed=true;std::mem::forget(words);
            }
        }
        self.deadline=None;
    }
}
impl Drop for Audition{fn drop(&mut self){self.stop();}}
