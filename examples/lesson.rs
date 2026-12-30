use classroom_core::{Admission, Participant, Room, StudentId, TeacherId};

fn main() {
    let teacher = TeacherId(1);
    let mut lesson = Room::new(10, teacher);
    let student = StudentId(2);
    if lesson.enter(student, "مریم").unwrap() == Admission::Waiting {
        println!("مریم وارد شد و منتظر شروع کلاس است.");
    }
    let session = lesson.start(teacher).unwrap();
    println!("استاد کلاس را شروع کرد.");
    lesson.raise_hand(session, student).unwrap();
    println!("مریم درخواست صحبت داد.");
    lesson.grant_audio(teacher, session, student).unwrap();
    println!("مریم اجازهٔ صحبت دارد و خودش می‌تواند میکروفون را روشن کند.");
    lesson.revoke_audio(teacher, session).unwrap();
    println!(
        "وضعیت پس از پاسخ استاد {:?}",
        lesson.media(session, Participant::Student(student))
    );
    lesson.end(teacher, session).unwrap();
    println!("کلاس برای همه پایان یافت.");
}
