use super::*;

fn require_admin(data: &Data, headers: &HeaderMap) -> ResultApi<()> {
    if !data.staff(headers)?.admin {
        return Err(forbidden());
    }
    Ok(())
}

async fn hash(app: &App, password: String) -> ResultApi<String> {
    if !auth::valid_password(&password) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "password_length"));
    }
    let slot = app
        .login_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| busy())?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        auth::hash_password(&password).map_err(|_| internal())
    })
    .await
    .map_err(|_| internal())?
}

pub(super) async fn admin_teachers(
    State(app): State<App>,
    headers: HeaderMap,
) -> ResultApi<Json<Vec<storage::TeacherSummary>>> {
    let data = app.data()?;
    require_admin(&data, &headers)?;
    Ok(Json(storage::teachers(&data.db)?))
}

pub(super) async fn admin_add_teacher(
    State(app): State<App>,
    headers: HeaderMap,
    Json(input): Json<Login>,
) -> ResultApi<(StatusCode, Json<storage::TeacherSummary>)> {
    require_admin(&*app.data()?, &headers)?;
    if !auth::valid_username(&input.username) {
        return Err(bad());
    }
    let hash = hash(&app, input.password).await?;
    let data = app.data()?;
    require_admin(&data, &headers)?;
    // The uniqueness check and insert share the same application lock.
    if storage::teacher(&data.db, &input.username)?.is_some() {
        return Err(ApiError(StatusCode::CONFLICT, "username_taken"));
    }
    storage::add_teacher(&data.db, &input.username, &hash)?;
    Ok((
        StatusCode::CREATED,
        Json(storage::TeacherSummary {
            id: data.db.last_insert_rowid(),
            username: input.username,
        }),
    ))
}

#[derive(Serialize)]
pub(super) struct ManagedClass {
    slug: String,
    title: String,
    teacher_id: i64,
    password_required: bool,
    live: bool,
}

impl ManagedClass {
    fn new(data: &Data, class: storage::Class) -> Self {
        Self {
            slug: class.slug,
            title: class.title,
            teacher_id: class.teacher,
            password_required: class.password_hash.is_some(),
            live: is_live(data, class.id),
        }
    }
}

fn is_live(data: &Data, class: i64) -> bool {
    data.rooms
        .get(&class)
        .is_some_and(|room| room.room.active_session().is_some())
}

pub(super) async fn admin_classes(
    State(app): State<App>,
    headers: HeaderMap,
) -> ResultApi<Json<Vec<ManagedClass>>> {
    let data = app.data()?;
    require_admin(&data, &headers)?;
    Ok(Json(
        storage::all_classes(&data.db)?
            .into_iter()
            .map(|class| ManagedClass::new(&data, class))
            .collect(),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ClassSettings {
    name: String,
    teacher_id: i64,
    password_required: bool,
    password: Option<String>,
}

impl ClassSettings {
    async fn new_password(&mut self, app: &App) -> ResultApi<Option<String>> {
        match (self.password_required, self.password.take()) {
            (true, Some(password)) => hash(app, password).await.map(Some),
            (false, Some(_)) => Err(bad()),
            (_, None) => Ok(None),
        }
    }
}

fn check_assignment(data: &Data, teacher_id: i64) -> ResultApi<()> {
    if !storage::is_teacher(&data.db, teacher_id)? {
        return Err(ApiError(StatusCode::BAD_REQUEST, "invalid_teacher"));
    }
    if storage::class_count(&data.db, teacher_id)? >= MAX_CLASSES_PER_TEACHER {
        return Err(busy());
    }
    Ok(())
}

fn missing_password() -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, "password_length")
}

pub(super) async fn admin_create(
    State(app): State<App>,
    headers: HeaderMap,
    Json(mut input): Json<ClassSettings>,
) -> ResultApi<(StatusCode, Json<ManagedClass>)> {
    require_admin(&*app.data()?, &headers)?;
    let title = clean_text(&input.name, 100)?.to_owned();
    let password_hash = input.new_password(&app).await?;
    if input.password_required && password_hash.is_none() {
        return Err(missing_password());
    }
    let slug = auth::random_id::<16>().map_err(|_| internal())?;
    let data = app.data()?;
    require_admin(&data, &headers)?;
    check_assignment(&data, input.teacher_id)?;
    let class = storage::create_class(&data.db, input.teacher_id, slug, title, password_hash)?;
    Ok((StatusCode::CREATED, Json(ManagedClass::new(&data, class))))
}

pub(super) async fn admin_edit(
    State(app): State<App>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(mut input): Json<ClassSettings>,
) -> ResultApi<Json<ManagedClass>> {
    require_admin(&*app.data()?, &headers)?;
    let title = clean_text(&input.name, 100)?.to_owned();
    let new_hash = input.new_password(&app).await?;
    let mut data = app.data()?;
    require_admin(&data, &headers)?;
    let class = storage::class(&data.db, &slug)?.ok_or_else(missing)?;
    if is_live(&data, class.id) {
        return Err(ApiError(StatusCode::CONFLICT, "class_is_live"));
    }
    if input.teacher_id != class.teacher {
        check_assignment(&data, input.teacher_id)?;
    }
    let password_hash = if input.password_required {
        Some(
            new_hash
                .or_else(|| class.password_hash.clone())
                .ok_or_else(missing_password)?,
        )
    } else {
        None
    };
    let access_changed = class.teacher != input.teacher_id || class.password_hash != password_hash;
    let class = storage::Class {
        teacher: input.teacher_id,
        title,
        password_hash,
        ..class
    };
    storage::update_class(&data.db, &class)?;
    if access_changed {
        data.rooms.remove(&class.id);
        data.guests.retain(|_, guest| guest.room != class.id);
    }
    Ok(Json(ManagedClass::new(&data, class)))
}
