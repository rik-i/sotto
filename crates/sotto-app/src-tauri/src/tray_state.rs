use std::sync::Mutex;

pub struct LastTranscript(pub Mutex<Option<String>>);