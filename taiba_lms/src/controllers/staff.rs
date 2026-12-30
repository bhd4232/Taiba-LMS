//! Staff accounts and their role on each site. An admin manages the roles of
//! the sites they administer, and nothing beyond them.

use std::collections::{HashMap, HashSet};

use axum::{http::StatusCode, Form};
use loco_rs::{
    auth::{
        session::{CurrentUser, Session},
        session_store,
    },
    prelude::*,
};
use serde::Serialize;

use crate::{
    controllers::admin::{access, forbidden},
    models::{
        _entities::{students, teachings},
        activity_logs, login_attempts,
        site_users::{self, Access, Role},
        sites,
        users::{self, RegisterParams},
    },
};

type SignedIn = CurrentUser<users::Model>;

#[derive(Debug, Serialize)]
struct Row {
    id: i64,
    name: String,
    email: String,
    roles: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ListPage {
    user_name: String,
    users: Vec<Row>,
}

#[derive(Debug, Serialize)]
struct RoleChoice {
    name: String,
    site_name: String,
    admin: bool,
    editor: bool,
}

#[derive(Debug, Serialize)]
struct UserPage {
    user_name: String,
    action: String,
    is_new: bool,
    name: String,
    email: String,
    roles: Vec<RoleChoice>,
    can_set_password: bool,
    error: Option<String>,
}

/// The signed-in admin's access and the sites they administer.
async fn managed(ctx: &AppContext, user: &users::Model) -> Result<(Access, Vec<sites::Model>)> {
    let access = access(ctx, user).await?;
    let sites: Vec<_> = sites::Model::all(&ctx.db)
        .await?
        .into_iter()
        .filter(|site| access.is_admin_of(site.id))
        .collect();
    if sites.is_empty() {
        return Err(forbidden());
    }
    Ok((access, sites))
}

async fn find(ctx: &AppContext, id: i64) -> Result<users::Model> {
    users::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .ok_or(Error::NotFound)
}

/// Whoever can set someone's password can sign in as them, so it takes an admin
/// role on every site where that person has any role.
async fn may_take_over(ctx: &AppContext, admin: &Access, target: &users::Model) -> Result<bool> {
    let mut theirs: Vec<i64> = site_users::Entity::find()
        .filter(site_users::Column::UserId.eq(target.id))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|row| row.site_id)
        .collect();
    // A student or an instructor belongs to a site without holding a role.
    theirs.extend(
        students::Entity::find()
            .filter(students::Column::UserId.eq(target.id))
            .all(&ctx.db)
            .await
            .map_err(ModelError::from)?
            .into_iter()
            .map(|row| row.site_id),
    );
    theirs.extend(
        teachings::Entity::find()
            .filter(teachings::Column::UserId.eq(target.id))
            .all(&ctx.db)
            .await
            .map_err(ModelError::from)?
            .into_iter()
            .map(|row| row.site_id),
    );
    Ok(theirs.iter().all(|site| admin.is_admin_of(*site)))
}

#[debug_handler]
async fn list(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    managed(&ctx, &user).await?;
    let sites = sites::Model::all(&ctx.db).await?;
    let memberships = site_users::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?;
    // Students have their own screen.
    let students: HashSet<i64> = students::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|row| row.user_id)
        .collect();
    let users = users::Entity::find()
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .filter(|person| {
            !students.contains(&person.id) || memberships.iter().any(|row| row.user_id == person.id)
        })
        .map(|person| Row {
            roles: memberships
                .iter()
                .filter(|row| row.user_id == person.id)
                .filter_map(|row| {
                    let site = sites.iter().find(|site| site.id == row.site_id)?;
                    let role = Role::parse(&row.role)?;
                    Some(format!("{}: {}", site.name_ar, role.label()))
                })
                .collect(),
            id: person.id,
            name: person.name,
            email: person.email,
        })
        .collect();
    format::render().view(
        &v,
        "admin/users.html",
        ListPage {
            user_name: user.name,
            users,
        },
    )
}

struct Screen {
    target: Option<i64>,
    name: String,
    email: String,
    /// Site id to the role key chosen for it.
    roles: HashMap<i64, String>,
    can_set_password: bool,
    error: Option<String>,
}

fn render(
    v: &TeraView,
    user: &users::Model,
    sites: &[sites::Model],
    screen: Screen,
) -> Result<Response> {
    let status = if screen.error.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    let roles = sites
        .iter()
        .map(|site| {
            let chosen = screen.roles.get(&site.id).map_or("", String::as_str);
            RoleChoice {
                name: format!("role_{}", site.id),
                site_name: site.name_ar.clone(),
                admin: chosen == "admin",
                editor: chosen == "editor",
            }
        })
        .collect();
    format::render().status(status).view(
        v,
        "admin/user.html",
        UserPage {
            user_name: user.name.clone(),
            action: screen.target.map_or_else(
                || "/admin/users".to_string(),
                |id| format!("/admin/users/{id}"),
            ),
            is_new: screen.target.is_none(),
            name: screen.name,
            email: screen.email,
            roles,
            can_set_password: screen.can_set_password,
            error: screen.error,
        },
    )
}

#[debug_handler]
async fn new_user(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    let (_, sites) = managed(&ctx, &user).await?;
    let screen = Screen {
        target: None,
        name: String::new(),
        email: String::new(),
        roles: HashMap::new(),
        can_set_password: true,
        error: None,
    };
    render(&v, &user, &sites, screen)
}

#[debug_handler]
async fn edit(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    let (access, sites) = managed(&ctx, &user).await?;
    let target = find(&ctx, id).await?;
    let roles = site_users::Entity::find()
        .filter(site_users::Column::UserId.eq(id))
        .all(&ctx.db)
        .await
        .map_err(ModelError::from)?
        .into_iter()
        .map(|row| (row.site_id, row.role))
        .collect();
    let screen = Screen {
        target: Some(id),
        can_set_password: may_take_over(&ctx, &access, &target).await?,
        name: target.name,
        email: target.email,
        roles,
        error: None,
    };
    render(&v, &user, &sites, screen)
}

fn chosen_roles(form: &HashMap<String, String>, sites: &[sites::Model]) -> HashMap<i64, String> {
    sites
        .iter()
        .map(|site| {
            let value = form
                .get(&format!("role_{}", site.id))
                .cloned()
                .unwrap_or_default();
            (site.id, value)
        })
        .collect()
}

/// Writes the roles chosen for the managed sites; other sites are untouched.
async fn apply_roles(ctx: &AppContext, user_id: i64, roles: &HashMap<i64, String>) -> Result<()> {
    for (&site_id, value) in roles {
        match Role::parse(value) {
            Some(role) => site_users::Model::grant(&ctx.db, user_id, site_id, role).await?,
            None => {
                site_users::Entity::delete_many()
                    .filter(site_users::Column::UserId.eq(user_id))
                    .filter(site_users::Column::SiteId.eq(site_id))
                    .exec(&ctx.db)
                    .await
                    .map_err(ModelError::from)?;
            }
        }
    }
    Ok(())
}

const SHORT_PASSWORD: &str = "كلمة المرور يجب ألا تقل عن 12 حرفاً";

#[debug_handler]
async fn create(
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response> {
    let (_, sites) = managed(&ctx, &user).await?;
    let field = |key: &str| form.get(key).map_or("", |v| v.trim()).to_string();
    let (name, email) = (field("name"), field("email").to_lowercase());
    let password = form.get("password").cloned().unwrap_or_default();
    let roles = chosen_roles(&form, &sites);

    let problem = if name.chars().count() < 2 {
        Some("الاسم مطلوب")
    } else if !email.contains('@') || !email.contains('.') {
        Some("البريد الإلكتروني غير صحيح")
    } else if password.chars().count() < users::MIN_PASSWORD_LENGTH {
        Some(SHORT_PASSWORD)
    } else if users::Model::find_by_email(&ctx.db, &email).await.is_ok() {
        Some("يوجد حساب بهذا البريد")
    } else {
        None
    };
    if let Some(problem) = problem {
        let screen = Screen {
            target: None,
            name,
            email,
            roles,
            can_set_password: true,
            error: Some(problem.to_string()),
        };
        return render(&v, &user, &sites, screen);
    }

    let created = users::Model::create_with_password(
        &ctx.db,
        &RegisterParams {
            email: email.clone(),
            password,
            name,
        },
    )
    .await?;
    apply_roles(&ctx, created.id, &roles).await?;
    activity_logs::Model::record(&ctx.db, &user.name, "إضافة", "مستخدم", &email).await?;
    format::redirect("/admin/users")
}

#[debug_handler]
async fn update(
    session: Session,
    CurrentUser(user): SignedIn,
    State(ctx): State<AppContext>,
    ViewEngine(v): ViewEngine<TeraView>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response> {
    let (access, sites) = managed(&ctx, &user).await?;
    let target = find(&ctx, id).await?;
    let can_set_password = may_take_over(&ctx, &access, &target).await?;
    let name = form.get("name").map_or("", |v| v.trim()).to_string();
    let password = form.get("password").cloned().unwrap_or_default();
    let mut roles = chosen_roles(&form, &sites);
    // Nobody can lock themselves out.
    if target.id == user.id {
        for site in &sites {
            roles.insert(site.id, "admin".to_string());
        }
    }

    let problem = if name.chars().count() < 2 {
        Some("الاسم مطلوب")
    } else if !password.is_empty() && password.chars().count() < users::MIN_PASSWORD_LENGTH {
        Some(SHORT_PASSWORD)
    } else {
        None
    };
    if let Some(problem) = problem {
        let screen = Screen {
            target: Some(id),
            name,
            email: target.email,
            roles,
            can_set_password,
            error: Some(problem.to_string()),
        };
        return render(&v, &user, &sites, screen);
    }
    if !password.is_empty() && !can_set_password {
        return Err(forbidden());
    }

    let email = target.email.clone();
    let pid = target.pid.to_string();
    let mut row = target.into_active_model();
    row.name = ActiveValue::set(name);
    let target = row.update(&ctx.db).await.map_err(ModelError::from)?;
    apply_roles(&ctx, id, &roles).await?;
    if !password.is_empty() {
        target
            .into_active_model()
            .reset_password(&ctx.db, &password)
            .await?;
        session_store::sign_out_everywhere(&ctx, &pid).await?;
        login_attempts::Model::forget_account(&ctx.db, &email).await?;
    }
    activity_logs::Model::record(&ctx.db, &user.name, "تعديل", "مستخدم", &email).await?;

    // Changing one's own password ends this session too.
    if id == user.id && !password.is_empty() {
        return Ok((session.clear(), format::redirect("/admin/login")?).into_response());
    }
    format::redirect("/admin/users")
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/admin/users", get(list))
        .add("/admin/users", post(create))
        .add("/admin/users/new", get(new_user))
        .add("/admin/users/{id}", post(update))
        .add("/admin/users/{id}", get(edit))
}
