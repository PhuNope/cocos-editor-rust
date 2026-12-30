//! Independent bounded control/report slot on the existing privately owned host.
use std::{fs::{self,OpenOptions},io::{ErrorKind,Write},path::Path,time::{Duration,Instant}};
use crate::application::{game_debug::Report,managed_game_lifecycle::GameFailure};
use super::{managed_game_worker::GameWorkerContext,web_compilation::read_plain};
pub(super) struct DebugIo{last:Instant}
impl DebugIo{
    pub fn new()->Self{Self{last:Instant::now()}}
    pub fn pump(&mut self,dir:&Path,ctx:&GameWorkerContext)->Result<(),GameFailure>{
        let file=dir.join("editor-debug-report.json");
        match fs::symlink_metadata(&file){
            Ok(m) if m.is_file()=>{
                let bytes=read_plain(&file,1024*1024).map_err(|_|GameFailure::Protocol)?;
                let report:Report=serde_json::from_slice(&bytes).map_err(|_|GameFailure::Protocol)?;
                ctx.publish_debug(report)?;fs::remove_file(file).map_err(|_|GameFailure::Protocol)?;self.last=Instant::now();
            },
            Err(e) if e.kind()==ErrorKind::NotFound&&self.last.elapsed()<Duration::from_secs(10)=>{},
            _=>return Err(GameFailure::Protocol),
        }
        let file=dir.join("editor-debug-command.json");
        match fs::symlink_metadata(&file){
            Ok(m) if m.is_file()=>return Ok(()),
            Err(e) if e.kind()==ErrorKind::NotFound=>{},
            _=>return Err(GameFailure::Protocol),
        }
        if let Some(req)=ctx.debug.take_request(){
            let bytes=serde_json::to_vec(&req).map_err(|_|GameFailure::Protocol)?;if bytes.len()>2048{return Err(GameFailure::Protocol)}
            let temp=dir.join("editor-debug-command.tmp");let mut f=OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|_|GameFailure::Protocol)?;
            f.write_all(&bytes).map_err(|_|GameFailure::Protocol)?;drop(f);fs::rename(temp,file).map_err(|_|GameFailure::Protocol)?;
        }Ok(())
    }
}
