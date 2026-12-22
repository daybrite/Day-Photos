use super::*;
use day_platform_android::java;
day_platform_android::java_class! {
    DayPhotos => dev.daybrite.photos.DayPhotos,
    methods {
        static fn access()->jint,
        static fn revision()->jlong,
        static fn snapshot()->jbyte[],
        static fn preview(id:jlong,side:jint,token:jlong)->jbyte[],
        static fn cancel(token:jlong)->jint,
    },
    native_methods {}
}
pub fn authorization(_: bool) -> Authorization {
    match java(|env| DayPhotos::access(env)) {
        Some(1) => Authorization::Full,
        Some(2) => Authorization::Limited,
        _ => Authorization::Denied,
    }
}
pub fn revision() -> u64 {
    java(|env| DayPhotos::revision(env)).unwrap_or_default() as u64
}
pub fn snapshot() -> Result<String, Error> {
    let data = java(|env| {
        let raw = DayPhotos::snapshot(env)?;
        env.convert_byte_array(&raw)
    })
    .ok_or(Error::Unavailable)?;
    if data.first() == Some(&0) {
        return Err(Error::Unavailable);
    }
    String::from_utf8(data).map_err(|_| Error::Decode)
}
pub fn cancel(serial: u64) {
    let _ = java(|env| DayPhotos::cancel(env, serial as i64));
}
pub fn preview(key: &str, side: u32, job: &Request) -> Result<Vec<u8>, Error> {
    let id = key.parse().map_err(|_| Error::Missing)?;
    java(|env| {
        let raw = DayPhotos::preview(env, id, side as i32, job.serial as i64)?;
        env.convert_byte_array(&raw)
    })
    .filter(|bytes| !bytes.is_empty())
    .ok_or(Error::Unavailable)
}
