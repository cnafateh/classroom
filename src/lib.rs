//! In-process classroom policy. Only a trusted server may call the teacher
//! operations or supply identity IDs. The web boundary is a separate layer.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};

pub const MAX_PARTICIPANTS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StudentId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeacherId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionId {
    room: u64,
    generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NotAssigned,
    InvalidName,
    Full,
    UnknownStudent,
    SessionEnded,
    AlreadyStarted,
    NotQueued,
    MicrophoneBusy,
    SessionIdExhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    Waiting,
    Joined(SessionId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    ListenOnly,
    MaySpeak,
    Presenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Participant {
    Teacher(TeacherId),
    Student(StudentId),
}

/// A reusable link owns at most one live session. A server serializes commands
/// per room and uses the session ID to reject delayed actions after a restart.
pub struct Room {
    id: u64,
    teacher: TeacherId,
    generation: u64,
    active: Option<SessionId>,
    students: BTreeMap<StudentId, String>,
    hands: VecDeque<StudentId>,
    speaker: Option<StudentId>,
}

impl Room {
    pub fn active_session(&self) -> Option<SessionId> {
        self.active
    }

    pub fn student_name(&self, id: StudentId) -> Option<&str> {
        self.students.get(&id).map(String::as_str)
    }

    pub fn students(&self) -> impl Iterator<Item = (StudentId, &str)> {
        self.students.iter().map(|(id, name)| (*id, name.as_str()))
    }

    pub fn speaker(&self) -> Option<StudentId> {
        self.speaker
    }

    pub fn new(id: u64, teacher: TeacherId) -> Self {
        Self {
            id,
            teacher,
            generation: 0,
            active: None,
            students: BTreeMap::new(),
            hands: VecDeque::new(),
            speaker: None,
        }
    }

    pub fn enter(&mut self, id: StudentId, name: &str) -> Result<Admission, Error> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
            return Err(Error::InvalidName);
        }
        if !self.students.contains_key(&id) && self.students.len() >= MAX_PARTICIPANTS - 1 {
            return Err(Error::Full);
        }
        self.students.insert(id, name.to_owned());
        Ok(self.active.map_or(Admission::Waiting, Admission::Joined))
    }

    pub fn start(&mut self, teacher: TeacherId) -> Result<SessionId, Error> {
        self.check_teacher(teacher)?;
        if let Some(session) = self.active {
            return Ok(session);
        }
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or(Error::SessionIdExhausted)?;
        let session = SessionId {
            room: self.id,
            generation: self.generation,
        };
        self.active = Some(session);
        Ok(session)
    }

    pub fn end(&mut self, teacher: TeacherId, session: SessionId) -> Result<(), Error> {
        self.check_teacher(teacher)?;
        self.check_session(session)?;
        self.active = None;
        self.students.clear();
        self.hands.clear();
        self.speaker = None;
        Ok(())
    }

    pub fn raise_hand(&mut self, session: SessionId, id: StudentId) -> Result<(), Error> {
        self.check_student(session, id)?;
        if self.speaker != Some(id) && !self.hands.contains(&id) {
            self.hands.push_back(id);
        }
        Ok(())
    }

    pub fn lower_hand(&mut self, session: SessionId, id: StudentId) -> Result<(), Error> {
        self.check_student(session, id)?;
        self.hands.retain(|queued| *queued != id);
        Ok(())
    }

    pub fn queue(&self, session: SessionId) -> Result<Vec<StudentId>, Error> {
        self.check_session(session)?;
        Ok(self.hands.iter().copied().collect())
    }

    pub fn hand_raised(&self, id: StudentId) -> bool {
        self.hands.contains(&id)
    }

    /// A grant permits publishing audio. It never turns on a microphone.
    pub fn grant_audio(
        &mut self,
        teacher: TeacherId,
        session: SessionId,
        id: StudentId,
    ) -> Result<(), Error> {
        self.check_teacher(teacher)?;
        self.check_student(session, id)?;
        if self.speaker == Some(id) {
            return Ok(());
        }
        if self.speaker.is_some() {
            return Err(Error::MicrophoneBusy);
        }
        if !self.hands.contains(&id) {
            return Err(Error::NotQueued);
        }
        self.hands.retain(|queued| *queued != id);
        self.speaker = Some(id);
        Ok(())
    }

    pub fn revoke_audio(&mut self, teacher: TeacherId, session: SessionId) -> Result<(), Error> {
        self.check_teacher(teacher)?;
        self.check_session(session)?;
        self.speaker = None;
        Ok(())
    }

    pub fn leave(&mut self, session: SessionId, id: StudentId) -> Result<(), Error> {
        self.check_student(session, id)?;
        self.students.remove(&id);
        self.hands.retain(|queued| *queued != id);
        if self.speaker == Some(id) {
            self.speaker = None;
        }
        Ok(())
    }

    pub fn cancel_wait(&mut self, id: StudentId) -> Result<(), Error> {
        if self.active.is_some() {
            return Err(Error::AlreadyStarted);
        }
        self.students.remove(&id);
        Ok(())
    }

    pub fn media(&self, session: SessionId, who: Participant) -> Result<Media, Error> {
        self.check_session(session)?;
        match who {
            Participant::Teacher(id) => {
                self.check_teacher(id)?;
                Ok(Media::Presenter)
            }
            Participant::Student(id) => {
                self.check_student(session, id)?;
                Ok(if self.speaker == Some(id) {
                    Media::MaySpeak
                } else {
                    Media::ListenOnly
                })
            }
        }
    }

    fn check_teacher(&self, id: TeacherId) -> Result<(), Error> {
        if id == self.teacher {
            Ok(())
        } else {
            Err(Error::NotAssigned)
        }
    }

    fn check_session(&self, session: SessionId) -> Result<(), Error> {
        if self.active == Some(session) {
            Ok(())
        } else {
            Err(Error::SessionEnded)
        }
    }

    fn check_student(&self, session: SessionId, id: StudentId) -> Result<(), Error> {
        self.check_session(session)?;
        if self.students.contains_key(&id) {
            Ok(())
        } else {
            Err(Error::UnknownStudent)
        }
    }
}
