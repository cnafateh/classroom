use classroom_core::{
    Admission, Error, MAX_PARTICIPANTS, Media, Participant, Room, StudentId, TeacherId,
};

const TEACHER: TeacherId = TeacherId(10);
const STUDENT: StudentId = StudentId(42);

#[test]
fn prejoin_requires_a_name_and_an_assigned_teacher() {
    let mut room = Room::new(1, TEACHER);
    assert_eq!(room.enter(STUDENT, "  "), Err(Error::InvalidName));
    assert_eq!(room.enter(STUDENT, "مهسا"), Ok(Admission::Waiting));
    assert_eq!(room.start(TeacherId(99)), Err(Error::NotAssigned));
    let session = room.start(TEACHER).unwrap();
    assert_eq!(
        room.media(session, Participant::Student(STUDENT)),
        Ok(Media::ListenOnly)
    );
    assert_eq!(
        room.media(session, Participant::Teacher(TEACHER)),
        Ok(Media::Presenter)
    );
    assert_eq!(room.start(TEACHER), Ok(session));
}

#[test]
fn same_display_name_does_not_share_identity_or_permission() {
    let mut room = Room::new(1, TEACHER);
    let session = room.start(TEACHER).unwrap();
    let other = StudentId(43);
    room.enter(STUDENT, "استاد").unwrap();
    room.enter(other, "استاد").unwrap();
    room.raise_hand(session, STUDENT).unwrap();
    room.grant_audio(TEACHER, session, STUDENT).unwrap();
    assert_eq!(
        room.media(session, Participant::Student(other)),
        Ok(Media::ListenOnly)
    );
    assert_eq!(
        room.media(session, Participant::Teacher(TeacherId(42))),
        Err(Error::NotAssigned)
    );
}

#[test]
fn retry_is_idempotent_and_capacity_reserves_the_teacher_seat() {
    let mut room = Room::new(1, TEACHER);
    for i in 1..MAX_PARTICIPANTS {
        room.enter(StudentId(i as u64), "دانشجو").unwrap();
    }
    assert_eq!(room.enter(STUDENT, "مریم"), Err(Error::Full));
    let session = room.start(TEACHER).unwrap();
    assert_eq!(
        room.enter(StudentId(1), "علی"),
        Ok(Admission::Joined(session))
    );
    room.leave(session, StudentId(1)).unwrap();
    assert_eq!(room.enter(STUDENT, "مریم"), Ok(Admission::Joined(session)));
}

#[test]
fn hand_queue_preserves_order_and_releases_the_microphone_on_exit() {
    let mut room = Room::new(1, TEACHER);
    let session = room.start(TEACHER).unwrap();
    let other = StudentId(43);
    room.enter(STUDENT, "علی").unwrap();
    room.enter(other, "زهرا").unwrap();
    assert_eq!(
        room.grant_audio(TEACHER, session, STUDENT),
        Err(Error::NotQueued)
    );
    room.raise_hand(session, STUDENT).unwrap();
    room.raise_hand(session, other).unwrap();
    room.raise_hand(session, STUDENT).unwrap();
    assert_eq!(room.queue(session).unwrap(), vec![STUDENT, other]);
    assert_eq!(
        room.grant_audio(TeacherId(99), session, STUDENT),
        Err(Error::NotAssigned)
    );
    room.grant_audio(TEACHER, session, STUDENT).unwrap();
    assert_eq!(
        room.grant_audio(TEACHER, session, other),
        Err(Error::MicrophoneBusy)
    );
    room.leave(session, STUDENT).unwrap();
    room.grant_audio(TEACHER, session, other).unwrap();
    assert_eq!(
        room.media(session, Participant::Student(other)),
        Ok(Media::MaySpeak)
    );
    room.revoke_audio(TEACHER, session).unwrap();
    assert_eq!(
        room.media(session, Participant::Student(other)),
        Ok(Media::ListenOnly)
    );
}

#[test]
fn ended_or_foreign_sessions_cannot_affect_a_new_lesson() {
    let mut room = Room::new(1, TEACHER);
    let old = room.start(TEACHER).unwrap();
    room.enter(STUDENT, "مریم").unwrap();
    room.raise_hand(old, STUDENT).unwrap();
    room.grant_audio(TEACHER, old, STUDENT).unwrap();
    room.end(TEACHER, old).unwrap();
    let next = room.start(TEACHER).unwrap();
    let mut other = Room::new(2, TEACHER);
    let foreign = other.start(TEACHER).unwrap();
    assert_eq!(room.end(TEACHER, old), Err(Error::SessionEnded));
    assert_eq!(other.end(TEACHER, old), Err(Error::SessionEnded));
    assert_eq!(room.raise_hand(foreign, STUDENT), Err(Error::SessionEnded));
    assert_eq!(room.queue(next).unwrap(), Vec::<StudentId>::new());
    assert_eq!(
        room.media(next, Participant::Student(STUDENT)),
        Err(Error::UnknownStudent)
    );
    room.enter(STUDENT, "مریم").unwrap();
    assert_eq!(
        room.media(next, Participant::Student(STUDENT)),
        Ok(Media::ListenOnly)
    );
}

#[test]
fn a_student_can_withdraw_before_or_after_the_lesson_starts() {
    let mut room = Room::new(1, TEACHER);
    room.enter(STUDENT, "مینا").unwrap();
    room.cancel_wait(STUDENT).unwrap();
    let session = room.start(TEACHER).unwrap();
    assert_eq!(
        room.raise_hand(session, STUDENT),
        Err(Error::UnknownStudent)
    );
    room.enter(STUDENT, "مینا").unwrap();
    room.raise_hand(session, STUDENT).unwrap();
    room.lower_hand(session, STUDENT).unwrap();
    assert!(room.queue(session).unwrap().is_empty());
    assert_eq!(room.cancel_wait(STUDENT), Err(Error::AlreadyStarted));
}
