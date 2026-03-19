use axum::{
    extract::{Form, Path, Query, State},
    response::{Html, Redirect},
    routing::{get, post},
    Router,
};
use askama::Template;
use serde::Deserialize;

use crate::{
    error::AppError,
    models::{repository::Repository, task::{Task, TaskStatus}},
    services::{agent_detection_service, local_scan_service, secrets_service, settings_service, task_service},
    templates::{LayoutTemplate, McpSetupPageTemplate, SettingsPageTemplate},
    AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/htmx", get(root))
        .route("/htmx/repos", get(repos_page))
        .route("/htmx/settings", get(settings_page))
        .route("/htmx/settings/default-agent", post(update_default_agent))
        .route("/htmx/settings/openrouter/connect", post(connect_openrouter))
        .route("/htmx/settings/openrouter/disconnect", post(disconnect_openrouter))
        .route("/htmx/settings/minimax/connect", post(connect_minimax))
        .route("/htmx/settings/minimax/disconnect", post(disconnect_minimax))
        .route("/htmx/mcp-setup", get(mcp_setup_page))
        .route("/htmx/board", get(board_page))
        .route("/htmx/fragments/board", get(board_fragment))
        .route("/htmx/fragments/tasks/{id}", get(task_drawer_fragment))
        .route("/htmx/tasks", post(create_task))
        .route("/htmx/tasks/{id}/start", post(start_task_action))
        .route("/htmx/tasks/{id}/cancel", post(cancel_task_action))
        .route("/htmx/tasks/{id}/approve", post(approve_task_action))
        .route("/htmx/tasks/{id}/request-changes", post(request_changes_action))
        .route("/htmx/tasks/{id}/mark-merged", post(mark_merged_action))
        .route("/htmx/tasks/{id}/mark-closed", post(mark_closed_action))
        .route("/htmx/tasks/{id}/move", post(move_task_action))
        .route("/htmx/tasks/{id}", get(task_page))
        .route("/htmx/diff/{task_id}", get(diff_page))
}

#[derive(Debug, Deserialize)]
struct BoardQuery {
    repo: Option<String>,
}

#[derive(Debug, Clone)]
struct HtmxProviderOption {
    id: String,
    name: String,
    enabled: bool,
    disabled_reason: Option<String>,
    models: Vec<agent_detection_service::AgentModel>,
}

#[derive(Debug, Clone, Default)]
struct HtmxSettingsView {
    default_agent_type: Option<String>,
    default_agent_model: Option<String>,
    agent_options: Vec<HtmxProviderOption>,
    openrouter_connected: bool,
    openrouter_model: Option<String>,
    minimax_connected: bool,
    minimax_model: Option<String>,
    github_connected: bool,
    github_username: Option<String>,
    github_oauth_configured: bool,
    gitlab_connected: bool,
    gitlab_username: Option<String>,
}

#[derive(Debug, Clone)]
struct HtmxMcpConfig {
    url: String,
    port: u16,
}

#[derive(Debug, Deserialize)]
struct DefaultAgentForm {
    default_agent_type: Option<String>,
    default_agent_model: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProviderSecretForm {
    api_key: String,
    model: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MoveTaskForm {
    column: String,
}

async fn root() -> Redirect {
    Redirect::to("/htmx/repos")
}

async fn repos_page(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let repos = load_repositories(&state).await?;
    let local_scan = local_scan_service::scan_for_repos(None).await.ok();
    let (has_github, has_gitlab) = load_git_provider_status(&state).await?;

    let registered_markup = if repos.is_empty() {
        "<div class=\"rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground\">No registered repositories yet.</div>".to_string()
    } else {
        repos.iter()
            .map(|repo| {
                format!(
                    "<a href=\"/htmx/board?repo={repo_id}\" class=\"retro-card rounded-lg border border-border bg-card p-4 shadow-sm transition hover:border-primary hover:bg-muted/70 hover:shadow-md\">
                        <div class=\"font-medium truncate\">{name}</div>
                        <div class=\"mt-2 text-xs text-muted-foreground\">Branch: {branch}</div>
                    </a>",
                    repo_id = repo.id,
                    name = escape_html(&repo.name),
                    branch = escape_html(&repo.default_branch),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let scan_markup = match local_scan {
        Some(scan) if scan.total > 0 => {
            let repos_markup = scan.repos.iter().take(12).map(|repo| {
                format!(
                    "<div class=\"retro-card rounded-lg border border-border bg-card p-3 shadow-sm\">
                        <div class=\"font-medium truncate\">{}</div>
                        <div class=\"mt-1 text-xs text-muted-foreground truncate\">{}</div>
                    </div>",
                    escape_html(&repo.name),
                    escape_html(&repo.path),
                )
            }).collect::<Vec<_>>().join("");
            format!(
                "<section class=\"space-y-3\">
                    <div class=\"text-sm text-muted-foreground\">Found {} local repositories in <code class=\"rounded bg-muted px-1 py-0.5 text-xs\">{}</code></div>
                    <div class=\"grid gap-3 md:grid-cols-2 xl:grid-cols-4\">{}</div>
                </section>",
                scan.total,
                escape_html(&scan.scan_path),
                repos_markup,
            )
        }
        Some(_) => "<div class=\"rounded-lg border p-6 text-sm text-muted-foreground\">No local repositories were found on this machine.</div>".to_string(),
        None => "<div class=\"rounded-lg border p-6 text-sm text-muted-foreground\">Local repository scan is currently unavailable.</div>".to_string(),
    };

    let git_warning = if has_github || has_gitlab {
        String::new()
    } else {
        "<div class=\"mb-6 rounded-lg border border-amber-500/30 bg-amber-500/5 p-4 text-sm\">
            <div class=\"font-medium text-foreground\">GitHub or GitLab token not configured</div>
            <div class=\"mt-1 text-muted-foreground\">Configure a provider in Settings to create pull requests from the HTMX flow.</div>
        </div>".to_string()
    };

    let body = format!(
        "<div class=\"mx-auto w-full max-w-6xl space-y-6\">
            <div class=\"text-center\">
                <h1 class=\"text-4xl font-bold tracking-tight\">AI Agent Board</h1>
                <p class=\"mt-3 text-lg text-muted-foreground\">Select your repositories</p>
            </div>
            <div class=\"retro-window rounded-lg border border-border bg-card p-4 shadow-sm\">
                <div class=\"flex flex-col gap-3 md:flex-row md:items-center md:justify-between\">
                    <div>
                        <div class=\"font-medium\">MCP setup is available</div>
                        <div class=\"text-sm text-muted-foreground\">Connect your IDE or CLI through the HTMX experience as well.</div>
                    </div>
                    <a href=\"/htmx/mcp-setup\" class=\"retro-btn inline-flex items-center justify-center rounded-md border px-3 py-2 text-sm font-medium\">Open MCP Setup</a>
                </div>
            </div>
            {git_warning}
            <section class=\"space-y-3\">
                <div class=\"text-sm text-muted-foreground\">{registered_count} registered repositories</div>
                <div class=\"grid gap-3 md:grid-cols-2 xl:grid-cols-4\">{registered_markup}</div>
            </section>
            {scan_markup}
        </div>",
        registered_count = repos.len(),
        registered_markup = registered_markup,
        git_warning = git_warning,
        scan_markup = scan_markup,
    );

    Ok(Html(render_layout("Repositories", "/htmx/repos", &body)))
}

async fn settings_page(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let view = load_settings_view(&state).await?;
    let mcp_config = load_mcp_config(&state);
    let body = render_settings_page_content(&view, &mcp_config.url);
    Ok(Html(render_layout("Settings", "/htmx/settings", &body)))
}

async fn mcp_setup_page(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let body = render_mcp_setup_page_content(&load_mcp_config(&state));
    Ok(Html(render_layout("MCP Setup", "/htmx/mcp-setup", &body)))
}

async fn update_default_agent(
    State(state): State<AppState>,
    Form(form): Form<DefaultAgentForm>,
) -> Result<Html<String>, AppError> {
    let agent_type = form
        .default_agent_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let agent_model = form
        .default_agent_model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    if let Some(ref selected) = agent_type {
        let options = load_provider_options(&state).await?;
        let is_usable = options.iter().any(|option| option.enabled && option.id == *selected);
        if !is_usable {
            return render_settings_fragment(
                &state,
                Some(("error", "Selected provider is not available in the Rust HTMX flow.")),
            )
            .await;
        }
    }

    match agent_type {
        Some(agent_type) => {
            state
                .db
                .call(move |conn| settings_service::set_setting(conn, "default_agent_type", &agent_type))
                .await?;
        }
        None => {
            state
                .db
                .call(|conn| settings_service::delete_setting(conn, "default_agent_type"))
                .await?;
        }
    }

    match agent_model {
        Some(agent_model) => {
            state
                .db
                .call(move |conn| settings_service::set_setting(conn, "default_agent_model", &agent_model))
                .await?;
        }
        None => {
            state
                .db
                .call(|conn| settings_service::delete_setting(conn, "default_agent_model"))
                .await?;
        }
    }

    render_settings_fragment(
        &state,
        Some(("success", "Default coding agent updated.")),
    )
    .await
}

async fn connect_openrouter(
    State(state): State<AppState>,
    Form(form): Form<ProviderSecretForm>,
) -> Result<Html<String>, AppError> {
    if form.api_key.trim().is_empty() {
        return render_settings_fragment(&state, Some(("error", "OpenRouter API key is required."))).await;
    }
    connect_ai_provider(&state, "openrouter", &form.api_key, form.model.as_deref()).await?;
    render_settings_fragment(
        &state,
        Some(("success", "OpenRouter credentials saved in Rust secret storage.")),
    )
    .await
}

async fn disconnect_openrouter(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    disconnect_ai_provider(&state, "openrouter").await?;
    render_settings_fragment(
        &state,
        Some(("success", "OpenRouter credentials removed.")),
    )
    .await
}

async fn connect_minimax(
    State(state): State<AppState>,
    Form(form): Form<ProviderSecretForm>,
) -> Result<Html<String>, AppError> {
    if form.api_key.trim().is_empty() {
        return render_settings_fragment(&state, Some(("error", "MiniMax API key is required."))).await;
    }
    connect_ai_provider(&state, "minimax", &form.api_key, form.model.as_deref()).await?;
    render_settings_fragment(
        &state,
        Some(("success", "MiniMax credentials saved in Rust secret storage.")),
    )
    .await
}

async fn disconnect_minimax(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    disconnect_ai_provider(&state, "minimax").await?;
    render_settings_fragment(
        &state,
        Some(("success", "MiniMax credentials removed.")),
    )
    .await
}

async fn board_page(
    State(state): State<AppState>,
    Query(query): Query<BoardQuery>,
) -> Result<Html<String>, AppError> {
    let repos = load_repositories(&state).await?;
    let providers = load_provider_options(&state).await?;
    let (default_agent_type, default_agent_model) = state
        .db
        .call(|conn| settings_service::get_default_agent(conn))
        .await?;
    let selected_repo = query
        .repo
        .clone()
        .or_else(|| repos.first().map(|repo| repo.id.clone()));
    let tasks = state
        .db
        .call({
            let selected_repo = selected_repo.clone();
            move |conn| task_service::get_all_tasks(conn, None, selected_repo.as_deref())
        })
        .await?;

    let repo_links = repos
        .iter()
        .map(|repo| {
            let active = selected_repo.as_deref() == Some(repo.id.as_str());
            format!(
                "<a href=\"/htmx/board?repo={id}\" class=\"rounded-full border px-3 py-1.5 text-sm {active_classes}\">{name}</a>",
                id = repo.id,
                active_classes = if active {
                    "border-primary bg-primary text-primary-foreground"
                } else {
                    "bg-background"
                },
                name = escape_html(&repo.name),
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let board_shell = render_board_shell(&repos, selected_repo.as_deref(), &tasks, None);
    let body = format!(
        "<div class=\"space-y-6\">
            <header class=\"flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between\">
                <div>
                    <h1 class=\"text-3xl font-bold tracking-tight\">Kanban Board</h1>
                    <p class=\"mt-1 text-sm text-muted-foreground\">Parallel HTMX board powered by the Rust backend.</p>
                </div>
                <div class=\"flex flex-wrap gap-2\">{repo_links}</div>
            </header>
            {create_task_form}
            {board_shell}
        </div>",
        repo_links = repo_links,
        create_task_form = render_create_task_form(
            selected_repo
                .as_deref()
                .and_then(|repo_id| repos.iter().find(|repo| repo.id == repo_id)),
            &providers,
            default_agent_type.as_deref(),
            default_agent_model.as_deref(),
        ),
        board_shell = board_shell,
    );

    Ok(Html(render_layout("Board", "/htmx/board", &body)))
}

async fn board_fragment(
    State(state): State<AppState>,
    Query(query): Query<BoardQuery>,
) -> Result<Html<String>, AppError> {
    let repos = load_repositories(&state).await?;
    let selected_repo = query
        .repo
        .clone()
        .or_else(|| repos.first().map(|repo| repo.id.clone()));
    let tasks = state
        .db
        .call({
            let selected_repo = selected_repo.clone();
            move |conn| task_service::get_all_tasks(conn, None, selected_repo.as_deref())
        })
        .await?;

    Ok(Html(render_board_shell(&repos, selected_repo.as_deref(), &tasks, None)))
}

#[derive(Debug, Deserialize)]
struct CreateTaskForm {
    repository_id: String,
    user_input: String,
    agent_type: Option<String>,
    agent_model: Option<String>,
    intent: Option<String>,
}

async fn create_task(
    State(state): State<AppState>,
    Form(form): Form<CreateTaskForm>,
) -> Result<Html<String>, AppError> {
    let providers = load_provider_options(&state).await?;
    if let Some(agent_type) = form.agent_type.as_deref() {
        match providers.iter().find(|provider| provider.id == agent_type) {
            Some(provider) if provider.enabled => {}
            Some(provider) => {
                return Err(AppError::Validation(
                    provider
                        .disabled_reason
                        .clone()
                        .unwrap_or_else(|| "Selected provider is unavailable".to_string()),
                ));
            }
            None => {
                return Err(AppError::Validation("Unknown provider selected".to_string()));
            }
        }
    }

    let input = crate::models::task::CreateTaskInput {
        repository_id: form.repository_id.clone(),
        user_input: form.user_input.trim().to_string(),
        title: None,
        description: None,
        repo_url: None,
        target_branch: None,
        context_files: None,
        build_command: None,
        agent_type: form.agent_type.clone(),
        agent_model: form.agent_model.clone(),
    };

    if input.user_input.is_empty() {
        return Err(AppError::Validation("Task description is required".to_string()));
    }

    let created_task = state
        .db
        .call(move |conn| {
            let service_input: task_service::CreateTaskServiceInput = input.into();
            task_service::create_task(conn, &service_input)
        })
        .await?;

    if form.intent.as_deref() == Some("start") {
        start_task_impl(&state, &created_task.id, &created_task).await?;
    }

    let repos = load_repositories(&state).await?;
    let refreshed_task = state
        .db
        .call({
            let task_id = created_task.id.clone();
            move |conn| task_service::get_task_by_id(conn, &task_id)
        })
        .await?;
    let tasks = state
        .db
        .call({
            let repository_id = form.repository_id.clone();
            move |conn| task_service::get_all_tasks(conn, None, Some(repository_id.as_str()))
        })
        .await?;

    Ok(Html(render_board_shell(
        &repos,
        Some(form.repository_id.as_str()),
        &tasks,
        if form.intent.as_deref() == Some("start") {
            Some(&refreshed_task)
        } else {
            None
        },
    )))
}

async fn task_drawer_fragment(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task = state
        .db
        .call({
            let id = id.clone();
            move |conn| task_service::get_task_by_id(conn, &id)
        })
        .await?;

    Ok(Html(render_task_drawer_panel(&task)))
}

async fn start_task_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task_id = id.clone();
    let task = state
        .db
        .call(move |conn| task_service::get_task_by_id(conn, &task_id))
        .await?;

    start_task_impl(&state, &id, &task).await?;

    render_task_action_response(&state, &id).await
}

async fn start_task_impl(state: &AppState, id: &str, task: &Task) -> Result<(), AppError> {
    if task.status != TaskStatus::Draft && task.status != TaskStatus::Failed {
        return Err(AppError::Validation(format!(
            "Cannot start task with status: {}. Expected: draft or failed",
            task.status
        )));
    }

    let title_slug: String = task
        .title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let title_slug = &title_slug[..title_slug.len().min(40)];
    let task_suffix = &id[..id.len().min(8)];
    let branch_name = format!("feature/{title_slug}-{task_suffix}");
    let is_retry = task.status == TaskStatus::Failed;

    let task_id = id.to_string();
    let branch_clone = branch_name.clone();
    state
        .db
        .call(move |conn| {
            task_service::update_task(
                conn,
                &task_id,
                &crate::models::task::UpdateTaskInput {
                    branch_name: Some(Some(branch_clone)),
                    status: Some(TaskStatus::Planning),
                    error: if is_retry { Some(None) } else { None },
                    ..Default::default()
                },
            )
        })
        .await?;

    state.sse_emitter.emit_status(id, "planning").await;

    let state_clone = state.clone();
    let id_clone = id.to_string();
    let task_clone = task.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::routes::tasks::start_agent_for_task(&state_clone, &id_clone, &task_clone).await {
            let task_id = id_clone.clone();
            let err_msg = e.to_string();
            let _ = state_clone
                .db
                .call(move |conn| {
                    task_service::update_task(
                        conn,
                        &task_id,
                        &crate::models::task::UpdateTaskInput {
                            status: Some(TaskStatus::Failed),
                            error: Some(Some(err_msg)),
                            ..Default::default()
                        },
                    )
                })
                .await;
            state_clone.sse_emitter.emit_status(&id_clone, "failed").await;
            state_clone.sse_emitter.emit_error(&id_clone, &e.to_string()).await;
        }
    });

    state.data_emitter.emit_change("task", "updated", Some(id));
    Ok(())
}

async fn cancel_task_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task_id = id.clone();
    state
        .db
        .call(move |conn| {
            task_service::update_task(
                conn,
                &task_id,
                &crate::models::task::UpdateTaskInput {
                    status: Some(TaskStatus::Canceled),
                    error: Some(Some("Task canceled by user".to_string())),
                    ..Default::default()
                },
            )
        })
        .await?;

    let _ = state.agent_service.cancel_agent(&id).await;
    state.sse_emitter.emit_error(&id, "Task canceled by user").await;
    state.sse_emitter.emit_status(&id, "canceled").await;
    state
        .data_emitter
        .emit_change("task", "updated", Some(&id));

    render_task_action_response(&state, &id).await
}

async fn approve_task_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task_id = id.clone();
    let task = state
        .db
        .call(move |conn| task_service::get_task_by_id(conn, &task_id))
        .await?;

    if task.status != TaskStatus::AwaitingReview && task.status != TaskStatus::Review {
        return Err(AppError::Validation(format!(
            "Cannot approve task with status: {}. Expected: awaiting_review or review",
            task.status.as_str()
        )));
    }

    let task_id = id.clone();
    state
        .db
        .call(move |conn| {
            task_service::update_task(
                conn,
                &task_id,
                &crate::models::task::UpdateTaskInput {
                    status: Some(TaskStatus::Approved),
                    ..Default::default()
                },
            )
        })
        .await?;
    state.sse_emitter.emit_status(&id, "approved").await;

    let _ = crate::routes::tasks::push_and_create_pr(state.clone(), id.clone(), task).await?;
    render_task_action_response(&state, &id).await
}

#[derive(Debug, Deserialize)]
struct RequestChangesForm {
    feedback: String,
}

async fn request_changes_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Form(form): Form<RequestChangesForm>,
) -> Result<Html<String>, AppError> {
    let feedback = form.feedback.trim().to_string();
    if feedback.is_empty() {
        return Err(AppError::Validation("Feedback is required".to_string()));
    }

    let task_id = id.clone();
    let update = crate::models::task::UpdateTaskInput {
        status: Some(TaskStatus::ChangesRequested),
        error: Some(Some(format!("Changes requested: {feedback}"))),
        ..Default::default()
    };

    state
        .db
        .call(move |conn| task_service::update_task(conn, &task_id, &update))
        .await?;
    state
        .data_emitter
        .emit_change("task", "updated", Some(&id));

    render_task_action_response(&state, &id).await
}

async fn mark_merged_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task_id = id.clone();
    state
        .db
        .call(move |conn| {
            task_service::update_task(
                conn,
                &task_id,
                &crate::models::task::UpdateTaskInput {
                    status: Some(TaskStatus::Done),
                    ..Default::default()
                },
            )
        })
        .await?;
    state
        .data_emitter
        .emit_change("task", "updated", Some(&id));

    render_task_action_response(&state, &id).await
}

async fn mark_closed_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task_id = id.clone();
    state
        .db
        .call(move |conn| {
            task_service::update_task(
                conn,
                &task_id,
                &crate::models::task::UpdateTaskInput {
                    status: Some(TaskStatus::Canceled),
                    ..Default::default()
                },
            )
        })
        .await?;
    state
        .data_emitter
        .emit_change("task", "updated", Some(&id));

    render_task_action_response(&state, &id).await
}

async fn move_task_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Form(form): Form<MoveTaskForm>,
) -> Result<Html<String>, AppError> {
    let next_status = column_to_task_status(&form.column)
        .ok_or_else(|| AppError::Validation("Invalid board column".to_string()))?;

    let task = state
        .db
        .call({
            let task_id = id.clone();
            move |conn| task_service::get_task_by_id(conn, &task_id)
        })
        .await?;

    let task_id = id.clone();
    state
        .db
        .call(move |conn| {
            task_service::update_task(
                conn,
                &task_id,
                &crate::models::task::UpdateTaskInput {
                    status: Some(next_status),
                    ..Default::default()
                },
            )
        })
        .await?;
    state
        .data_emitter
        .emit_change("task", "updated", Some(&id));

    let repos = load_repositories(&state).await?;
    let tasks = state
        .db
        .call({
            let repo_id = task.repository_id.clone();
            move |conn| task_service::get_all_tasks(conn, None, repo_id.as_deref())
        })
        .await?;

    Ok(Html(render_board_shell(
        &repos,
        task.repository_id.as_deref(),
        &tasks,
        None,
    )))
}

async fn task_page(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task = state
        .db
        .call({
            let id = id.clone();
            move |conn| task_service::get_task_by_id(conn, &id)
        })
        .await?;

    let body = format!(
        "<div class=\"mx-auto max-w-5xl space-y-6\">
            <a href=\"/htmx/board{repo_query}\" class=\"inline-flex items-center gap-2 text-sm text-muted-foreground hover:text-foreground\">&larr; Back to board</a>
            <header class=\"flex flex-col gap-3 lg:flex-row lg:items-start lg:justify-between\">
                <div>
                    <h1 class=\"text-3xl font-bold tracking-tight\">{title}</h1>
                    <p class=\"mt-1 text-sm text-muted-foreground\">Status: <span class=\"font-medium text-foreground\">{status}</span></p>
                </div>
                <div class=\"rounded-full border px-3 py-1.5 text-sm\">{agent}</div>
            </header>
            <div class=\"grid gap-6 lg:grid-cols-3\" x-data=\"{{ tab: 'overview' }}\">
                <section class=\"lg:col-span-2 rounded-xl border bg-card p-6 shadow-sm\">
                    <div class=\"mb-4 flex flex-wrap gap-2\">
                        {tabs}
                    </div>
                    <div x-show=\"tab === 'overview'\" x-cloak class=\"space-y-4\">
                        <div>
                            <h2 class=\"text-lg font-semibold\">Overview</h2>
                            <p class=\"mt-2 whitespace-pre-wrap text-sm text-muted-foreground\">{description}</p>
                        </div>
                    </div>
                    <div x-show=\"tab === 'logs'\" x-cloak class=\"space-y-4\">
                        <h2 class=\"text-lg font-semibold\">Logs</h2>
                        <div class=\"rounded-lg border bg-muted/50 p-4 text-sm text-muted-foreground\">Live SSE log streaming will attach here in the next interaction layer.</div>
                    </div>
                    <div x-show=\"tab === 'chat'\" x-cloak class=\"space-y-4\">
                        <h2 class=\"text-lg font-semibold\">Chat</h2>
                        <div class=\"rounded-lg border bg-muted/50 p-4 text-sm text-muted-foreground\">Chat streaming and tool activity badges will attach here.</div>
                    </div>
                    <div x-show=\"tab === 'changes'\" x-cloak class=\"space-y-4\">
                        <h2 class=\"text-lg font-semibold\">Changes</h2>
                        <a href=\"/htmx/diff/{task_id}\" class=\"inline-flex items-center justify-center rounded-md border px-3 py-2 text-sm font-medium\">Open diff page</a>
                    </div>
                </section>
                <aside class=\"rounded-xl border bg-card p-6 shadow-sm\">
                    <h2 class=\"text-lg font-semibold\">Actions</h2>
                    <div class=\"mt-4 space-y-3\">
                        {actions}
                    </div>
                </aside>
            </div>
        </div>",
        repo_query = task.repository_id.as_ref().map(|repo_id| format!("?repo={repo_id}")).unwrap_or_default(),
        title = escape_html(&task.title),
        status = escape_html(task.status.as_str()),
        agent = escape_html(task.agent_type.as_deref().unwrap_or("Default agent")),
        tabs = render_task_tabs(),
        description = escape_html(&task.description),
        task_id = task.id,
        actions = render_action_placeholders(&task),
    );

    Ok(Html(render_layout("Task Detail", "/htmx/board", &body)))
}

async fn diff_page(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
) -> Result<Html<String>, AppError> {
    let task = state
        .db
        .call({
            let task_id = task_id.clone();
            move |conn| task_service::get_task_by_id(conn, &task_id)
        })
        .await?;

    let body = format!(
        "<div class=\"space-y-6\">
            <a href=\"/htmx/tasks/{task_id}\" class=\"inline-flex items-center gap-2 text-sm text-muted-foreground hover:text-foreground\">&larr; Back to task</a>
            <header>
                <h1 class=\"text-3xl font-bold tracking-tight\">Diff Viewer</h1>
                <p class=\"mt-1 text-sm text-muted-foreground\">Task: {title}</p>
                <p class=\"mt-1 text-sm text-muted-foreground\">Status: {status}</p>
            </header>
            {content}
        </div>",
        task_id = task.id,
        title = escape_html(&task.title),
        status = escape_html(task.status.as_str()),
        content = render_diff_page_content(&task),
    );

    Ok(Html(render_layout("Diff", "/htmx/board", &body)))
}

fn render_layout(title: &str, current_path: &str, body: &str) -> String {
    let nav = [
        ("/htmx/repos", "Repos"),
        ("/htmx/settings", "Settings"),
        ("/htmx/mcp-setup", "MCP"),
        ("/htmx/board", "Board"),
    ]
    .into_iter()
    .map(|(href, label)| {
        let active = current_path == href;
        format!(
            "<a href=\"{href}\" data-current=\"{active}\" class=\"rounded-md px-3 py-2 text-sm font-medium {classes}\">{label}</a>",
            href = href,
            active = active,
            classes = if active {
                "bg-primary text-primary-foreground"
            } else {
                "text-muted-foreground hover:text-foreground hover:bg-muted"
            },
            label = label,
        )
    })
    .collect::<Vec<_>>()
    .join("");

    LayoutTemplate {
        title: &escape_html(title),
        nav_html: &nav,
        body_html: body,
        inline_style: shared_inline_style(),
        inline_scripts: shared_inline_scripts(),
    }
    .render()
    .unwrap_or_else(|_| body.to_string())
}

fn shared_inline_style() -> &'static str {
    r#"
                    [x-cloak] { display: none !important; }
                    :root {
                      --background: #f4efe3;
                      --foreground: #1f261d;
                      --card: #fbf7ec;
                      --muted: #e8dfca;
                      --muted-foreground: #6b7263;
                      --border: #9f9a89;
                      --primary: #2e5d3f;
                      --primary-foreground: #f4f0e5;
                      --accent: #b36b2d;
                    }
                    html.dark {
                      --background: #1b1f18;
                      --foreground: #e8e1cc;
                      --card: #22281f;
                      --muted: #2f352a;
                      --muted-foreground: #a2ad94;
                      --border: #4f5748;
                      --primary: #84b787;
                      --primary-foreground: #1d241c;
                      --accent: #d6a26b;
                    }
                    body {
                      background:
                        linear-gradient(to right, rgba(47, 56, 40, 0.06) 1px, transparent 1px),
                        linear-gradient(to bottom, rgba(47, 56, 40, 0.06) 1px, transparent 1px),
                        radial-gradient(circle at top, rgba(130, 160, 120, 0.2), transparent 38%),
                        var(--background);
                      background-size: 24px 24px, 24px 24px, auto, auto;
                      color: var(--foreground);
                      font-family: "IBM Plex Sans", "Avenir Next", "Segoe UI", sans-serif;
                    }
                    h1, h2, h3 {
                      font-family: "IBM Plex Mono", "SFMono-Regular", Menlo, monospace;
                      letter-spacing: 0.01em;
                    }
                    code, pre, .font-mono {
                      font-family: "IBM Plex Mono", "SFMono-Regular", Menlo, monospace;
                    }
                    .bg-card { background-color: var(--card); }
                    .bg-muted { background-color: var(--muted); }
                    .text-muted-foreground { color: var(--muted-foreground); }
                    .border-border { border-color: var(--border); }
                    .bg-primary { background-color: var(--primary); }
                    .text-primary-foreground { color: var(--primary-foreground); }
                    .border-primary { border-color: var(--primary); }
                    .rounded-xl, .rounded-lg, .rounded-md {
                      border-radius: 0.35rem !important;
                    }
                    .shadow-sm, .shadow-md, .shadow-2xl {
                      box-shadow: 4px 4px 0 rgba(50, 57, 41, 0.28) !important;
                    }
                    button, a[class*='rounded'], input, select, textarea {
                      transition: transform 120ms ease, box-shadow 120ms ease, border-color 120ms ease;
                    }
                    button:hover, a[class*='rounded']:hover {
                      transform: translateY(-1px);
                    }
                    button:active, a[class*='rounded']:active {
                      transform: translateY(1px);
                    }
                    header {
                      border-bottom-style: solid;
                      border-bottom-width: 2px;
                    }
                    .text-accent {
                      color: var(--accent);
                    }
                    .retro-window {
                      border: 2px solid var(--border);
                      background: var(--card);
                      box-shadow: 6px 6px 0 rgba(32, 39, 30, 0.28);
                    }
                    .retro-toolbar {
                      border-bottom: 2px solid var(--border);
                      background: linear-gradient(180deg, rgba(167, 152, 120, 0.25), rgba(167, 152, 120, 0.08));
                    }
                    .retro-card {
                      border: 2px solid var(--border);
                      background: var(--card);
                      box-shadow: 3px 3px 0 rgba(32, 39, 30, 0.22);
                    }
                    .retro-btn {
                      border: 2px solid var(--border);
                      background: var(--card);
                      color: var(--foreground);
                      font-family: "IBM Plex Mono", "SFMono-Regular", Menlo, monospace;
                      font-size: 12px;
                      letter-spacing: 0.01em;
                    }
                    .retro-btn-primary {
                      border: 2px solid color-mix(in oklab, var(--primary) 72%, #000 28%);
                      background: var(--primary);
                      color: var(--primary-foreground);
                    }
                    .retro-input {
                      border: 2px solid var(--border);
                      background: color-mix(in oklab, var(--card) 88%, var(--muted) 12%);
                      color: var(--foreground);
                    }
                    .retro-chip {
                      border: 2px solid var(--border);
                      background: color-mix(in oklab, var(--muted) 85%, var(--card) 15%);
                      color: var(--foreground);
                      font-family: "IBM Plex Mono", "SFMono-Regular", Menlo, monospace;
                    }
                    .retro-stream {
                      border: 2px solid var(--border);
                      background: color-mix(in oklab, var(--muted) 70%, var(--card) 30%);
                    }
                    .d2h-wrapper, .d2h-file-wrapper, .d2h-file-header, .d2h-file-diff, .d2h-file-list-wrapper {
                      background: var(--card);
                      color: var(--foreground);
                    }
                    .d2h-file-header, .d2h-file-list-wrapper {
                      border-color: var(--border) !important;
                    }
                    .d2h-file-name, .d2h-tag, .d2h-file-stats, .d2h-code-line, .d2h-code-side-line, .d2h-code-linenumber, .d2h-info {
                      color: var(--foreground);
                    }
                    .d2h-file-list-title, .d2h-file-list-line {
                      color: var(--muted-foreground);
                    }
                    .d2h-file-side-diff, .d2h-code-side-emptyplaceholder, .d2h-code-side-linenumber {
                      background: var(--card);
                    }
                    .d2h-del {
                      background-color: rgba(244, 63, 94, 0.14) !important;
                    }
                    .d2h-ins {
                      background-color: rgba(16, 185, 129, 0.14) !important;
                    }
                    .d2h-code-line del, .d2h-code-side-line del {
                      background-color: rgba(244, 63, 94, 0.26);
                    }
                    .d2h-code-line ins, .d2h-code-side-line ins {
                      background-color: rgba(16, 185, 129, 0.26);
                      text-decoration: none;
                    }
                    .d2h-file-list-wrapper {
                      border-radius: 0.75rem;
                    }
"#
}

fn shared_inline_scripts() -> &'static str {
    r#"
                    function themeController() {
                      return {
                        theme: localStorage.getItem('agent-board-htmx-theme') || 'light',
                        toggleTheme() {
                          this.theme = this.theme === 'dark' ? 'light' : 'dark';
                          localStorage.setItem('agent-board-htmx-theme', this.theme);
                        }
                      };
                    }

                    function taskStream(taskId, initialStatus) {
                      return {
                        taskId,
                        status: initialStatus,
                        prUrl: '',
                        connectionStatus: 'disconnected',
                        timeoutWarning: '',
                        terminalMessage: '',
                        errorMessage: '',
                        chatInput: '',
                        chatSending: false,
                        chatError: '',
                        showRequestChanges: false,
                        logs: [],
                        chatMessages: [],
                        toolActivities: [],
                        streamItems: [],
                        eventSource: null,
                        pushStreamItem(kind, payload) {
                          this.streamItems.push({
                            id: crypto.randomUUID(),
                            kind,
                            ...payload,
                          });
                        },
                        start() {
                          if (!this.taskId) return;
                          if (this.eventSource) this.eventSource.close();
                          const url = `/api/tasks/${this.taskId}/logs`;
                          this.eventSource = new EventSource(url);
                          this.connectionStatus = 'connecting';
                          this.eventSource.onopen = () => {
                            this.connectionStatus = 'connected';
                            this.errorMessage = '';
                          };
                          this.eventSource.addEventListener('log', (event) => {
                            try {
                              const data = JSON.parse(event.data);
                              this.logs.push({
                                id: crypto.randomUUID(),
                                level: data.level || 'info',
                                message: data.message || '',
                                timestamp: data.timestamp || new Date().toISOString(),
                              });
                            } catch (_err) {}
                          });
                          this.eventSource.addEventListener('status', (event) => {
                            try {
                              const data = JSON.parse(event.data);
                              this.status = data.status || this.status;
                            } catch (_err) {}
                          });
                          this.eventSource.addEventListener('timeout_warning', (event) => {
                            try {
                              const data = JSON.parse(event.data);
                              this.timeoutWarning = data.message || 'This task is approaching its timeout.';
                            } catch (_err) {}
                          });
                          this.eventSource.addEventListener('chat_message', (event) => {
                            try {
                              const data = JSON.parse(event.data);
                              this.chatMessages.push({
                                id: data.id || crypto.randomUUID(),
                                role: data.role || 'assistant',
                                content: data.content || '',
                              });
                              this.pushStreamItem('chat', {
                                role: data.role || 'assistant',
                                content: data.content || '',
                              });
                            } catch (_err) {}
                          });
                          this.eventSource.addEventListener('tool_activity', (event) => {
                            try {
                              const data = JSON.parse(event.data);
                              const existingIndex = this.toolActivities.findIndex((tool) => tool.id === data.id && data.id);
                              if (existingIndex >= 0) {
                                this.toolActivities[existingIndex] = {
                                  ...this.toolActivities[existingIndex],
                                  ...data,
                                  name: data.name || this.toolActivities[existingIndex].name,
                                  summary: data.summary || this.toolActivities[existingIndex].summary,
                                };
                              } else {
                                this.toolActivities.push({
                                  id: data.id || crypto.randomUUID(),
                                  name: data.name || 'Tool',
                                  status: data.status || 'running',
                                  summary: data.summary || '',
                                });
                              }
                              this.pushStreamItem('tool', {
                                name: data.name || 'Tool',
                                status: data.status || 'running',
                                summary: data.summary || '',
                              });
                            } catch (_err) {}
                          });
                          this.eventSource.addEventListener('complete', (event) => {
                            try {
                              const data = JSON.parse(event.data);
                              this.terminalMessage = data.message || 'Task completed successfully.';
                              if (data.pr_url) this.prUrl = data.pr_url;
                            } catch (_err) {
                              this.terminalMessage = 'Task completed successfully.';
                            }
                            this.connectionStatus = 'disconnected';
                            this.stop();
                          });
                          this.eventSource.addEventListener('error', (event) => {
                            try {
                              const data = JSON.parse(event.data);
                              this.errorMessage = data.message || 'Task stream error';
                            } catch (_err) {
                              this.errorMessage = 'Task stream disconnected';
                            }
                            this.connectionStatus = 'error';
                            this.stop();
                            setTimeout(() => this.reconnect(), 3000);
                          });
                        },
                        reconnect() {
                          this.stop();
                          this.start();
                        },
                        async sendChat() {
                          this.chatError = '';
                          const message = (this.chatInput || '').trim();
                          if (!message) return;
                          this.chatSending = true;
                          this.chatMessages.push({
                            id: crypto.randomUUID(),
                            role: 'user',
                            content: message,
                          });
                          this.pushStreamItem('chat', {
                            role: 'user',
                            content: message,
                          });
                          this.chatInput = '';
                          try {
                            const response = await fetch(`/api/tasks/${this.taskId}/feedback`, {
                              method: 'POST',
                              headers: { 'Content-Type': 'application/json' },
                              body: JSON.stringify({ message }),
                            });
                            if (!response.ok) {
                              const payload = await response.json().catch(() => ({}));
                              throw new Error(payload?.message || payload?.error || `Request failed (${response.status})`);
                            }
                            if (!this.eventSource) this.start();
                          } catch (err) {
                            this.chatError = err?.message || 'Failed to send message';
                          } finally {
                            this.chatSending = false;
                          }
                        },
                        stop() {
                          if (this.eventSource) {
                            this.eventSource.close();
                            this.eventSource = null;
                          }
                        }
                      };
                    }

                    function createTaskModalController(repositoryId, initialProvider, initialModel, providerModels) {
                      return {
                        repositoryId,
                        createModalOpen: false,
                        providerMenuOpen: false,
                        selectedProvider: localStorage.getItem('agent-board-htmx-last-provider') || initialProvider || '',
                        selectedModel: localStorage.getItem('agent-board-htmx-last-model') || initialModel || '',
                        providerModels: providerModels || {},
                        quickAddLabel: 'Board',
                        defaultIntent: 'draft',
                        openCreateModal(intent = 'draft', label = 'Board') {
                          this.defaultIntent = intent || 'draft';
                          this.quickAddLabel = label || 'Board';
                          this.createModalOpen = true;
                          this.$nextTick(() => {
                            if (this.$refs.intentInput) {
                              this.$refs.intentInput.value = this.defaultIntent;
                            }
                          });
                        },
                        closeCreateModal() {
                          this.createModalOpen = false;
                          this.providerMenuOpen = false;
                          this.quickAddLabel = 'Board';
                          this.defaultIntent = 'draft';
                        },
                        toggleProviderMenu() {
                          this.providerMenuOpen = !this.providerMenuOpen;
                        },
                        providerGlyph(providerId) {
                          const brands = {
                            'claude-code': 'A',
                            'codex': 'C',
                            'gemini': 'G',
                            'copilot': 'Co',
                            'openrouter': 'O',
                            'minimax': 'M',
                          };
                          return brands[providerId] || '?';
                        },
                        providerTone(providerId) {
                          const tones = {
                            'claude-code': 'bg-amber-500',
                            'codex': 'bg-emerald-500',
                            'gemini': 'bg-sky-500',
                            'copilot': 'bg-slate-600',
                            'openrouter': 'bg-indigo-500',
                            'minimax': 'bg-rose-500',
                          };
                          return tones[providerId] || 'bg-slate-400';
                        },
                        selectProvider(providerId) {
                          this.selectedProvider = providerId;
                          this.providerMenuOpen = false;
                        },
                        hasModelsForSelectedProvider() {
                          return Array.isArray(this.providerModels[this.selectedProvider]) && this.providerModels[this.selectedProvider].length > 0;
                        },
                        init() {
                          if (this.selectedProvider && !this.hasModelsForSelectedProvider()) {
                            this.selectedModel = '';
                          }
                          this.$watch('selectedProvider', (value) => {
                            if (value) localStorage.setItem('agent-board-htmx-last-provider', value);
                            const models = this.providerModels[value] || [];
                            if (models.length === 0) {
                              this.selectedModel = '';
                            } else if (!models.includes(this.selectedModel)) {
                              this.selectedModel = models[0];
                            }
                          });
                          this.$watch('selectedModel', (value) => {
                            if (value) localStorage.setItem('agent-board-htmx-last-model', value);
                          });
                        }
                      };
                    }

                    function settingsAgentFormController(initialProvider, initialModel, providerModels) {
                      return {
                        selectedProvider: initialProvider || '',
                        selectedModel: initialModel || '',
                        providerModels: providerModels || {},
                        hasModelsForSelectedProvider() {
                          return Array.isArray(this.providerModels[this.selectedProvider]) && this.providerModels[this.selectedProvider].length > 0;
                        },
                        init() {
                          if (this.selectedProvider && !this.hasModelsForSelectedProvider()) {
                            this.selectedModel = '';
                          }
                          this.$watch('selectedProvider', (value) => {
                            const models = this.providerModels[value] || [];
                            if (models.length === 0) {
                              this.selectedModel = '';
                            } else if (!models.includes(this.selectedModel)) {
                              this.selectedModel = models[0];
                            }
                          });
                        }
                      };
                    }

                    function mcpSetupController() {
                      return {
                        tab: 'claude-code',
                        copiedTab: '',
                        async copySnippet(snippet) {
                          try {
                            await navigator.clipboard.writeText(snippet);
                            this.copiedTab = this.tab;
                            setTimeout(() => {
                              if (this.copiedTab === this.tab) this.copiedTab = '';
                            }, 1500);
                          } catch (_err) {}
                        }
                      };
                    }

                    function diff2htmlController(initialFormat = 'side-by-side') {
                      return {
                        outputFormat: initialFormat,
                        instance: null,
                        draw() {
                          const source = this.$refs.diffSource;
                          const target = this.$refs.diffTarget;
                          if (!source || !target || typeof Diff2HtmlUI === 'undefined') return;

                          const diffString = source.textContent || '';
                          if (!diffString.trim()) return;

                          target.innerHTML = '';
                          this.instance = new Diff2HtmlUI(target, diffString, {
                            drawFileList: true,
                            fileListToggle: true,
                            fileListStartVisible: false,
                            fileContentToggle: false,
                            matching: 'lines',
                            outputFormat: this.outputFormat,
                            synchronisedScroll: true,
                            highlight: true,
                            stickyFileHeaders: true,
                            renderNothingWhenEmpty: false,
                          });

                          this.instance.draw();
                          if (typeof this.instance.highlightCode === 'function') {
                            this.instance.highlightCode();
                          }
                          if (typeof this.instance.synchronisedScroll === 'function' && this.outputFormat === 'side-by-side') {
                            this.instance.synchronisedScroll();
                          }
                        },
                        setOutputFormat(format) {
                          this.outputFormat = format;
                          this.draw();
                        },
                        init() {
                          this.draw();
                        }
                      };
                    }
"#
}

fn board_column_label(status: &str) -> &'static str {
    match status {
        "review" | "awaiting_review" | "pr_created" | "plan_review" | "changes_requested"
        | "merge_conflicts" => "In Review",
        "refining" | "pending_approval" | "approved" | "coding" | "planning"
        | "in_progress" => "In Progress",
        "done" => "Done",
        "failed" => "Failed",
        "canceled" => "Canceled",
        _ => "To Do",
    }
}

fn column_to_task_status(column_id: &str) -> Option<TaskStatus> {
    match column_id {
        "todo" => Some(TaskStatus::Draft),
        "inProgress" => Some(TaskStatus::InProgress),
        "inReview" => Some(TaskStatus::Review),
        "done" => Some(TaskStatus::Done),
        "failed" => Some(TaskStatus::Failed),
        "canceled" => Some(TaskStatus::Canceled),
        _ => None,
    }
}

fn render_board_column(column_id: &str, label: &str, tasks: &[Task], quick_add_enabled: bool) -> String {
    let (text_color, bg_color, border_color, empty_border) = match column_id {
        "todo" => (
            "text-slate-700 dark:text-slate-300",
            "bg-slate-100/90 dark:bg-slate-800/50",
            "border-slate-300 dark:border-slate-700",
            "border-slate-400/30",
        ),
        "inProgress" => (
            "text-blue-700 dark:text-blue-300",
            "bg-blue-50 dark:bg-blue-900/20",
            "border-blue-300 dark:border-blue-700",
            "border-blue-400/30",
        ),
        "inReview" => (
            "text-violet-700 dark:text-violet-300",
            "bg-violet-50 dark:bg-violet-900/20",
            "border-violet-300 dark:border-violet-700",
            "border-violet-400/30",
        ),
        "done" => (
            "text-emerald-700 dark:text-emerald-300",
            "bg-emerald-50 dark:bg-emerald-900/20",
            "border-emerald-300 dark:border-emerald-700",
            "border-emerald-400/30",
        ),
        "failed" => (
            "text-rose-700 dark:text-rose-300",
            "bg-rose-50 dark:bg-rose-900/20",
            "border-rose-300 dark:border-rose-700",
            "border-rose-400/30",
        ),
        "canceled" => (
            "text-zinc-700 dark:text-zinc-300",
            "bg-zinc-50 dark:bg-zinc-800/30",
            "border-zinc-300 dark:border-zinc-700",
            "border-zinc-400/30",
        ),
        _ => (
            "text-slate-700 dark:text-slate-300",
            "bg-slate-100/90 dark:bg-slate-800/50",
            "border-slate-300 dark:border-slate-700",
            "border-slate-400/30",
        ),
    };
    let cards = tasks
        .iter()
        .filter(|task| board_column_label(task.status.as_str()) == label)
        .map(|task| {
            format!(
                "<button
                    type=\"button\"
                    class=\"block w-full cursor-grab rounded-lg border bg-card p-3 text-left shadow-sm transition-all duration-200 hover:-translate-y-0.5 hover:shadow-md hover:border-accent active:cursor-grabbing\"
                    draggable=\"true\"
                    @dragstart=\"handleDragStart('{id}')\"
                    @dragend=\"clearDrag()\"
                    @click=\"drawerOpen = true\"
                    hx-get=\"/htmx/fragments/tasks/{id}\"
                    hx-target=\"#task-drawer-panel\"
                    hx-swap=\"innerHTML\"
                >
                    <div class=\"font-medium\">{title}</div>
                    <div class=\"mt-2 text-xs text-muted-foreground\">{status}</div>
                </button>",
                id = task.id,
                title = escape_html(&task.title),
                status = escape_html(task.status.as_str()),
            )
        })
        .collect::<Vec<_>>()
        .join("");

    format!(
        "<section
            id=\"{column_id}\"
            class=\"min-w-[280px] max-w-[320px] rounded-lg border {border_color} {bg_color} shadow-sm\"
            @dragover.prevent=\"dragOverColumn = '{column_id}'\"
            @dragleave=\"if (dragOverColumn === '{column_id}') dragOverColumn = null\"
            @drop.prevent=\"handleDrop('{column_id}')\"
            :class=\"dragOverColumn === '{column_id}' ? 'ring-2 ring-primary/40' : ''\"
        >
            <div class=\"flex items-center justify-between border-b border-inherit px-3 py-2.5\">
                <div class=\"flex items-center gap-2\">
                    <h2 class=\"text-sm font-semibold {text_color}\">{label}</h2>
                    <span class=\"inline-flex h-5 min-w-5 items-center justify-center rounded-full bg-white/80 px-1.5 text-xs font-medium {text_color} dark:bg-slate-950/30\">{count}</span>
                </div>
                {quick_add}
            </div>
            <div class=\"p-2\">
                <div class=\"space-y-2 min-h-[120px]\">
                    {content}
                </div>
            </div>
        </section>",
        column_id = column_id,
        border_color = border_color,
        bg_color = bg_color,
        text_color = text_color,
        label = label,
        count = tasks.iter().filter(|task| board_column_label(task.status.as_str()) == label).count(),
        quick_add = if quick_add_enabled {
            let intent = column_default_intent(label);
            format!(
                "<button type=\"button\" title=\"Quick add task\" class=\"inline-flex h-7 w-7 items-center justify-center rounded-full border border-current/20 bg-white/80 text-sm font-semibold {text_color} dark:bg-slate-950/20\" @click=\"$dispatch('htmx-open-create-modal', {{ intent: '{intent}', label: '{label}' }})\">+</button>",
                text_color = text_color,
                intent = intent,
                label = escape_html(label),
            )
        } else {
            String::new()
        },
        content = if cards.is_empty() {
            format!(
                "<div class=\"flex h-20 items-center justify-center rounded-md border border-dashed {empty_border}\"><p class=\"text-xs text-muted-foreground\">No tasks</p></div>",
                empty_border = empty_border,
            )
        } else {
            cards
        },
    )
}

fn render_board_shell(
    _repos: &[Repository],
    _selected_repo: Option<&str>,
    tasks: &[Task],
    open_task: Option<&Task>,
) -> String {
    let columns = [
        ("todo", "To Do"),
        ("inProgress", "In Progress"),
        ("inReview", "In Review"),
        ("done", "Done"),
        ("failed", "Failed"),
        ("canceled", "Canceled"),
    ];
    let column_markup = columns
        .iter()
        .map(|(column_id, label)| render_board_column(column_id, label, tasks, column_supports_quick_add(label)))
        .collect::<Vec<_>>()
        .join("");

    format!(
        "<div id=\"board-shell\" x-data=\"{{
                drawerOpen: {drawer_open},
                draggingTaskId: null,
                dragOverColumn: null,
                handleDragStart(taskId) {{
                    this.draggingTaskId = taskId;
                }},
                clearDrag() {{
                    this.draggingTaskId = null;
                    this.dragOverColumn = null;
                }},
                handleDrop(columnId) {{
                    if (!this.draggingTaskId) return;
                    const taskId = this.draggingTaskId;
                    this.clearDrag();
                    htmx.ajax('POST', `/htmx/tasks/${{taskId}}/move`, {{
                        target: '#board-shell',
                        swap: 'outerHTML',
                        values: {{ column: columnId }}
                    }});
                }}
            }}\" class=\"relative\">
            <section class=\"retro-window overflow-hidden rounded-xl border bg-card p-4 shadow-sm\">
                <div class=\"max-w-full overflow-x-auto pb-4\">
                    <div class=\"flex w-max min-w-full gap-4\">{column_markup}</div>
                </div>
            </section>
            <div
                x-cloak
                x-show=\"drawerOpen\"
                class=\"fixed inset-y-0 right-0 z-50 w-[640px] max-w-[96vw] border-l bg-[color:var(--background)]/96 p-4 shadow-2xl backdrop-blur\"
            >
                <div class=\"retro-window flex h-full flex-col rounded-xl border bg-card shadow-sm\">
                    <div class=\"retro-toolbar mb-0 flex items-center justify-between border-b px-4 py-3\">
                        <h2 class=\"text-lg font-semibold\">Task Drawer</h2>
                        <button type=\"button\" class=\"retro-btn rounded-md border px-2 py-1 text-sm\" @click=\"drawerOpen = false\">Close</button>
                    </div>
                    <div id=\"task-drawer-panel\" class=\"flex-1 space-y-4 overflow-y-auto p-4 text-sm text-muted-foreground\">
                        {drawer_panel}
                    </div>
                </div>
            </div>
        </div>",
        drawer_open = if open_task.is_some() { "true" } else { "false" },
        column_markup = column_markup,
        drawer_panel = open_task
            .map(render_task_drawer_panel)
            .unwrap_or_else(|| "Select a task card to load the HTMX drawer.".to_string()),
    )
}

fn render_task_drawer_panel(task: &Task) -> String {
    format!(
        "<div x-data=\"taskStream('{task_id}', '{status_key}')\" x-init=\"start()\" class=\"space-y-4\">
            <div>
                <div class=\"text-xs uppercase tracking-wide text-muted-foreground\">Task</div>
                <h3 class=\"mt-1 text-xl font-semibold\">{title}</h3>
                <div class=\"mt-2 text-sm text-muted-foreground\">Status: <span x-text=\"status\">{status}</span></div>
            </div>
            <div class=\"retro-window rounded-lg border bg-card p-3\">
                <div class=\"mb-2 text-xs uppercase tracking-wide text-muted-foreground\">Actions</div>
                <div class=\"mb-3 grid gap-2 sm:grid-cols-2\">
                    <a href=\"/htmx/diff/{task_id}\" class=\"retro-btn inline-flex items-center justify-center gap-2 rounded-md border px-3 py-2 text-sm font-medium\"><i class=\"fa-solid fa-code-compare\"></i>Diff</a>
                    <a href=\"/htmx/tasks/{task_id}\" class=\"retro-btn inline-flex items-center justify-center gap-2 rounded-md border px-3 py-2 text-sm font-medium\"><i class=\"fa-solid fa-bars-staggered\"></i>Detail</a>
                </div>
                <div class=\"space-y-3\">
                    {actions}
                </div>
            </div>
            <div class=\"rounded-lg border bg-muted/50 p-4\">
                <div class=\"text-sm font-medium\">Description</div>
                <p class=\"mt-2 whitespace-pre-wrap text-sm text-muted-foreground\">{description}</p>
            </div>
            {changes_preview}
            <div class=\"grid gap-3\">
                <div class=\"rounded-lg border p-3 text-sm\">
                    <div class=\"font-medium\">Connection</div>
                    <div class=\"mt-1 text-muted-foreground\" x-text=\"connectionStatus\"></div>
                </div>
                <div x-show=\"timeoutWarning\" x-cloak class=\"rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm text-amber-900 dark:text-amber-100\">
                    <div class=\"font-medium\">Timeout warning</div>
                    <div class=\"mt-1\" x-text=\"timeoutWarning\"></div>
                </div>
                <div x-show=\"errorMessage\" x-cloak class=\"rounded-lg border border-rose-500/40 bg-rose-500/10 p-3 text-sm text-rose-900 dark:text-rose-100\">
                    <div class=\"font-medium\">Stream error</div>
                    <div class=\"mt-1\" x-text=\"errorMessage\"></div>
                </div>
                <div x-show=\"terminalMessage\" x-cloak class=\"rounded-lg border border-emerald-500/40 bg-emerald-500/10 p-3 text-sm text-emerald-900 dark:text-emerald-100\">
                    <div class=\"font-medium\">Task update</div>
                    <div class=\"mt-1\" x-text=\"terminalMessage\"></div>
                </div>
            </div>
            <section class=\"retro-window rounded-lg border p-4\">
                <div class=\"mb-2 flex items-center justify-between gap-3\">
                    <div class=\"text-sm font-medium\">Activity stream</div>
                    <div class=\"text-xs text-muted-foreground\">Chat and tool activity feed</div>
                </div>
                <div class=\"retro-stream max-h-[34vh] min-h-[220px] space-y-2 overflow-y-auto rounded-md bg-muted/40 p-3\">
                    <template x-for=\"item in streamItems\" :key=\"item.id\">
                        <div class=\"rounded-md border border-border bg-card px-3 py-2\">
                            <div class=\"mb-1 flex items-center gap-2 text-[11px] uppercase tracking-wide\">
                                <span x-show=\"item.kind === 'chat'\" class=\"rounded bg-blue-100 px-1.5 py-0.5 text-blue-800 dark:bg-blue-900/40 dark:text-blue-200\">Chat</span>
                                <span x-show=\"item.kind === 'tool'\" class=\"rounded bg-amber-100 px-1.5 py-0.5 text-amber-800 dark:bg-amber-900/40 dark:text-amber-200\">Tool</span>
                                <span x-show=\"item.kind === 'log'\" class=\"rounded bg-zinc-100 px-1.5 py-0.5 text-zinc-800 dark:bg-zinc-800 dark:text-zinc-200\">Log</span>
                                <span x-show=\"item.role\" class=\"text-muted-foreground\" x-text=\"item.role\"></span>
                                <span x-show=\"item.level\" class=\"text-muted-foreground\" x-text=\"item.level\"></span>
                            </div>
                            <div class=\"text-sm whitespace-pre-wrap\" x-show=\"item.kind === 'chat'\" x-text=\"item.content\"></div>
                            <div class=\"text-sm whitespace-pre-wrap\" x-show=\"item.kind === 'log'\" x-text=\"item.message\"></div>
                            <div x-show=\"item.kind === 'tool'\" class=\"text-sm\">
                                <div class=\"font-medium\" x-text=\"item.name\"></div>
                                <div class=\"text-xs text-muted-foreground\" x-text=\"item.status\"></div>
                                <div class=\"mt-1 whitespace-pre-wrap\" x-text=\"item.summary\"></div>
                            </div>
                        </div>
                    </template>
                    <div x-show=\"streamItems.length === 0\" class=\"text-sm text-muted-foreground\">Waiting for activity...</div>
                </div>
                <form class=\"mt-3 space-y-2\" @submit.prevent=\"sendChat()\">
                        <textarea x-model=\"chatInput\" rows=\"3\" class=\"retro-input w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" placeholder=\"Send instructions to the task...\"></textarea>
                    <div x-show=\"chatError\" x-cloak class=\"rounded-md border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-700 dark:text-rose-300\" x-text=\"chatError\"></div>
                    <button type=\"submit\" class=\"retro-btn retro-btn-primary w-full rounded-md bg-primary px-3 py-2 text-sm font-medium text-primary-foreground disabled:opacity-60\" :disabled=\"chatSending || !chatInput.trim()\">
                        <span x-show=\"!chatSending\">Send message</span>
                        <span x-show=\"chatSending\" x-cloak>Sending...</span>
                    </button>
                </form>
            </section>
            <section class=\"retro-window rounded-lg border p-4\">
                <div class=\"mb-2 flex items-center justify-between gap-3\">
                    <div class=\"text-sm font-medium\">Live logs</div>
                    <div class=\"text-xs text-muted-foreground\">Detailed execution output</div>
                </div>
                <div class=\"max-h-56 space-y-2 overflow-y-auto rounded-md bg-muted/40 p-3\">
                    <template x-for=\"log in logs\" :key=\"log.id\">
                        <div class=\"rounded-md border border-border bg-card px-3 py-2\">
                            <div class=\"mb-1 text-[11px] uppercase tracking-wide text-muted-foreground\" x-text=\"log.level\"></div>
                            <div class=\"whitespace-pre-wrap text-sm\" x-text=\"log.message\"></div>
                        </div>
                    </template>
                    <div x-show=\"logs.length === 0\" class=\"text-sm text-muted-foreground\">Waiting for log events...</div>
                </div>
            </section>
        </div>",
        title = escape_html(&task.title),
        status = escape_html(task.status.as_str()),
        status_key = escape_html(task.status.as_str()),
        description = escape_html(&task.description),
        changes_preview = render_task_drawer_changes_preview(task),
        actions = render_task_actions(task),
        task_id = task.id,
    )
}

fn render_task_actions(task: &Task) -> String {
    let action = match task.status {
        TaskStatus::Draft | TaskStatus::Failed => Some((
            format!("/htmx/tasks/{}/start", task.id),
            "<i class=\"fa-solid fa-play\"></i><span>Start</span>",
            "retro-btn-primary bg-primary text-primary-foreground inline-flex items-center gap-2",
        )),
        TaskStatus::Planning | TaskStatus::Refining | TaskStatus::Coding | TaskStatus::InProgress => Some((
            format!("/htmx/tasks/{}/cancel", task.id),
            "<i class=\"fa-solid fa-stop\"></i><span>Cancel</span>",
            "border border-border inline-flex items-center gap-2",
        )),
        _ => None,
    };

    if matches!(task.status, TaskStatus::Review | TaskStatus::AwaitingReview | TaskStatus::PrCreated) {
            let has_pr = task.pr_url.as_ref().is_some() || matches!(task.status, TaskStatus::PrCreated);
            let view_pr = task.pr_url.as_ref().map(|url| {
                format!(
                    "<a href=\"{url}\" target=\"_blank\" rel=\"noreferrer\" class=\"retro-btn inline-flex items-center justify-center rounded-md border px-3 py-2 text-sm font-medium\">View PR</a>",
                    url = escape_html(url),
                )
            }).unwrap_or_default();
            let pr_state = if has_pr {
                "<div class=\"retro-chip rounded-md border px-2 py-1 text-xs\">PR created</div>".to_string()
            } else {
                "<div class=\"retro-chip rounded-md border px-2 py-1 text-xs\">PR not created</div>".to_string()
            };
            let create_pr_button = if has_pr {
                String::new()
            } else {
                format!(
                    "<button
                        type=\"button\"
                        class=\"retro-btn retro-btn-primary rounded-md bg-primary px-3 py-2 text-sm font-medium text-primary-foreground\"
                        hx-post=\"/htmx/tasks/{task_id}/approve\"
                        hx-target=\"#task-drawer-panel\"
                        hx-swap=\"innerHTML\"
                    >Create PR</button>",
                    task_id = task.id,
                )
            };

            format!(
                "<div class=\"space-y-2\">
                    <div class=\"flex flex-wrap items-center gap-2\">
                    {pr_state}
                    {create_pr_button}
                    <button type=\"button\" class=\"retro-btn rounded-md border px-3 py-2 text-sm font-medium\" @click=\"showRequestChanges = !showRequestChanges\">Request Changes</button>
                    <button
                        type=\"button\"
                        class=\"retro-btn rounded-md border px-3 py-2 text-sm font-medium\"
                        hx-post=\"/htmx/tasks/{task_id}/mark-merged\"
                        hx-target=\"#task-drawer-panel\"
                        hx-swap=\"innerHTML\"
                    >Mark Merged</button>
                    <button
                        type=\"button\"
                        class=\"retro-btn rounded-md border px-3 py-2 text-sm font-medium\"
                        hx-post=\"/htmx/tasks/{task_id}/mark-closed\"
                        hx-target=\"#task-drawer-panel\"
                        hx-swap=\"innerHTML\"
                    >Mark Closed</button>
                    {view_pr}
                    </div>
                    <form
                        x-show=\"showRequestChanges\"
                        x-cloak
                        class=\"space-y-2 rounded-md border border-dashed p-3\"
                        hx-post=\"/htmx/tasks/{task_id}/request-changes\"
                        hx-target=\"#task-drawer-panel\"
                        hx-swap=\"innerHTML\"
                    >
                        <textarea name=\"feedback\" rows=\"3\" class=\"retro-input w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" placeholder=\"Describe the changes you'd like the agent to make...\"></textarea>
                        <button type=\"submit\" class=\"retro-btn w-full rounded-md border px-3 py-2 text-sm font-medium\">Submit change request</button>
                    </form>
                </div>",
                task_id = task.id,
                pr_state = pr_state,
                create_pr_button = create_pr_button,
                view_pr = view_pr,
            )
    } else {
        match action {
            Some((endpoint, label, classes)) => format!(
            "<button
                type=\"button\"
                class=\"retro-btn rounded-md px-3 py-2 text-sm font-medium {classes}\"
                hx-post=\"{endpoint}\"
                hx-target=\"#task-drawer-panel\"
                hx-swap=\"innerHTML\"
            >{label}</button>",
            classes = classes,
            endpoint = endpoint,
            label = label,
        ),
            None => "<div class=\"rounded-md border border-dashed px-3 py-2 text-sm text-muted-foreground\">No inline HTMX action for this status yet.</div>".to_string(),
        }
    }
}

async fn render_task_action_response(
    state: &AppState,
    task_id: &str,
) -> Result<Html<String>, AppError> {
    let task = state
        .db
        .call({
            let task_id = task_id.to_string();
            move |conn| task_service::get_task_by_id(conn, &task_id)
        })
        .await?;
    let repos = load_repositories(state).await?;
    let tasks = state
        .db
        .call({
            let repo_id = task.repository_id.clone();
            move |conn| task_service::get_all_tasks(conn, None, repo_id.as_deref())
        })
        .await?;

    Ok(Html(format!(
        "<div id=\"board-shell\" hx-swap-oob=\"outerHTML\">{board}</div>{drawer}",
        board = render_board_shell(&repos, task.repository_id.as_deref(), &tasks, Some(&task)),
        drawer = render_task_drawer_panel(&task),
    )))
}

fn render_task_tabs() -> String {
    [
        ("overview", "Overview"),
        ("chat", "Chat"),
        ("logs", "Logs"),
        ("changes", "Changes"),
    ]
    .into_iter()
    .map(|(value, label)| {
        format!(
            "<button type=\"button\" class=\"rounded-md border px-3 py-2 text-sm\" :class=\"tab === '{value}' ? 'bg-primary text-primary-foreground border-primary' : 'bg-background'\" @click=\"tab = '{value}'\">{label}</button>"
        )
    })
    .collect::<Vec<_>>()
    .join("")
}

#[derive(Debug, Default, Deserialize)]
struct HtmxChangesPayload {
    #[serde(default)]
    files: Vec<HtmxFileChange>,
    #[serde(default)]
    diff: String,
}

#[derive(Debug, Default, Deserialize)]
struct HtmxFileChange {
    path: String,
    #[serde(default = "default_file_change_status")]
    status: String,
    #[serde(default)]
    additions: i64,
    #[serde(default)]
    deletions: i64,
    #[serde(rename = "oldContent")]
    old_content: Option<String>,
    #[serde(rename = "newContent")]
    new_content: Option<String>,
}

fn default_file_change_status() -> String {
    "modified".to_string()
}

fn parse_changes_payload(task: &Task) -> HtmxChangesPayload {
    let Some(changes_data) = task.changes_data.as_deref() else {
        return HtmxChangesPayload::default();
    };

    serde_json::from_str::<HtmxChangesPayload>(changes_data).unwrap_or_default()
}

fn render_diff_page_content(task: &Task) -> String {
    let payload = parse_changes_payload(task);

    if payload.files.is_empty() {
        return "<section class=\"rounded-xl border bg-card p-10 text-center shadow-sm\">
                <div class=\"mx-auto max-w-md space-y-2\">
                    <h2 class=\"text-lg font-semibold\">No changes found</h2>
                    <p class=\"text-sm text-muted-foreground\">This task has not made any code changes yet.</p>
                </div>
            </section>"
            .to_string();
    }

    if !payload.diff.trim().is_empty() {
        return render_diff2html_page_content(&payload);
    }

    render_diff_page_content_fallback(&payload)
}

fn render_diff2html_page_content(payload: &HtmxChangesPayload) -> String {
    let total_additions: i64 = payload.files.iter().map(|file| file.additions).sum();
    let total_deletions: i64 = payload.files.iter().map(|file| file.deletions).sum();
    let file_count = payload.files.len();
    let escaped_diff = escape_html(&payload.diff);
    let raw_diff = format!(
        "<details class=\"rounded-xl border bg-card p-4 shadow-sm\">
            <summary class=\"cursor-pointer text-sm font-medium\">Raw patch</summary>
            <pre class=\"mt-3 overflow-x-auto rounded-lg bg-muted p-4 text-xs leading-6\">{}</pre>
        </details>",
        escaped_diff,
    );

    format!(
        "<section class=\"rounded-xl border bg-card p-4 shadow-sm\">
            <div class=\"flex flex-wrap items-center gap-4 text-sm\">
                <div class=\"font-medium\">Diff summary</div>
                <div class=\"font-mono text-emerald-600 dark:text-emerald-400\">+{total_additions}</div>
                <div class=\"font-mono text-rose-600 dark:text-rose-400\">-{total_deletions}</div>
                <div class=\"text-muted-foreground\">{file_count} files</div>
            </div>
        </section>
        <section class=\"overflow-hidden rounded-xl border bg-card shadow-sm\" x-data=\"diff2htmlController('side-by-side')\" x-init=\"init()\">
            <div class=\"flex items-center justify-between border-b bg-muted/30 px-4 py-3\">
                <div>
                    <div class=\"text-sm font-medium\">Render mode</div>
                    <div class=\"text-xs text-muted-foreground\">Diff2Html renders the persisted git patch directly.</div>
                </div>
                <div class=\"inline-flex items-center gap-2 rounded-lg border bg-background p-1\">
                    <button type=\"button\" class=\"rounded-md px-3 py-2 text-sm font-medium\" :class=\"outputFormat === 'side-by-side' ? 'bg-primary text-primary-foreground' : 'text-muted-foreground'\" @click=\"setOutputFormat('side-by-side')\">Split</button>
                    <button type=\"button\" class=\"rounded-md px-3 py-2 text-sm font-medium\" :class=\"outputFormat === 'line-by-line' ? 'bg-primary text-primary-foreground' : 'text-muted-foreground'\" @click=\"setOutputFormat('line-by-line')\">Unified</button>
                </div>
            </div>
            <script type=\"text/plain\" id=\"diff2html-source\" x-ref=\"diffSource\">{escaped_diff}</script>
            <div class=\"h-[780px] overflow-auto p-4 xl:min-h-[780px]\">
                <div id=\"diff2html-root\" x-ref=\"diffTarget\"></div>
            </div>
        </section>
        {raw_diff}",
        total_additions = total_additions,
        total_deletions = total_deletions,
        file_count = file_count,
        escaped_diff = escaped_diff,
        raw_diff = raw_diff,
    )
}

fn render_diff_page_content_fallback(payload: &HtmxChangesPayload) -> String {

    let total_additions: i64 = payload.files.iter().map(|file| file.additions).sum();
    let total_deletions: i64 = payload.files.iter().map(|file| file.deletions).sum();
    let initial_path = payload.files[0].path.clone();
    let file_count = payload.files.len();

    let file_list = payload
        .files
        .iter()
        .map(|file| render_diff_file_list_item(file))
        .collect::<Vec<_>>()
        .join("");
    let file_panels = payload
        .files
        .iter()
        .map(|file| render_diff_file_panel(file))
        .collect::<Vec<_>>()
        .join("");
    let raw_diff = if payload.diff.trim().is_empty() {
        String::new()
    } else {
        format!(
            "<details class=\"rounded-xl border bg-card p-4 shadow-sm\">
                <summary class=\"cursor-pointer text-sm font-medium\">Raw patch</summary>
                <pre class=\"mt-3 overflow-x-auto rounded-lg bg-muted p-4 text-xs leading-6\">{}</pre>
            </details>",
            escape_html(&payload.diff),
        )
    };

    format!(
        "<section class=\"rounded-xl border bg-card p-4 shadow-sm\">
            <div class=\"flex flex-wrap items-center gap-4 text-sm\">
                <div class=\"font-medium\">Diff summary</div>
                <div class=\"font-mono text-emerald-600 dark:text-emerald-400\">+{total_additions}</div>
                <div class=\"font-mono text-rose-600 dark:text-rose-400\">-{total_deletions}</div>
                <div class=\"text-muted-foreground\">{file_count} files</div>
            </div>
        </section>
        <section class=\"overflow-hidden rounded-xl border bg-card shadow-sm\" x-data=\"{{ selectedPath: '{initial_path}', splitView: true, fileFilter: '' }}\">
            <div class=\"flex flex-col lg:flex-row\">
                <aside class=\"w-full border-b lg:h-[780px] lg:w-80 lg:flex-shrink-0 lg:border-b-0 lg:border-r\">
                    <div class=\"border-b bg-muted/30 px-4 py-3\">
                        <div class=\"text-sm font-medium\">Changed Files</div>
                        <div class=\"text-xs text-muted-foreground\">{file_count} files</div>
                        <div class=\"mt-3\">
                            <input
                                type=\"search\"
                                x-model=\"fileFilter\"
                                placeholder=\"Filter files\"
                                class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm\"
                            />
                        </div>
                    </div>
                    <div class=\"max-h-72 space-y-2 overflow-y-auto p-2 lg:max-h-[728px]\">
                        {file_list}
                    </div>
                </aside>
                <div class=\"min-w-0 flex-1\">
                    <div class=\"flex items-center justify-between border-b bg-muted/30 px-4 py-3\">
                        <div class=\"text-sm text-muted-foreground\">Review the persisted task changes_data directly from the Rust server.</div>
                        <button type=\"button\" class=\"rounded-md border px-3 py-2 text-sm font-medium\" @click=\"splitView = !splitView\" x-text=\"splitView ? 'Switch to unified' : 'Switch to split'\"></button>
                    </div>
                    <div class=\"h-[780px] overflow-y-auto xl:min-h-[780px]\">
                        {file_panels}
                    </div>
                </div>
            </div>
        </section>
        {raw_diff}",
        total_additions = total_additions,
        total_deletions = total_deletions,
        file_count = file_count,
        initial_path = escape_html(&initial_path),
        file_list = file_list,
        file_panels = file_panels,
        raw_diff = raw_diff,
    )
}

fn render_task_drawer_changes_preview(task: &Task) -> String {
    let payload = parse_changes_payload(task);

    if payload.files.is_empty() {
        return String::new();
    }

    let total_additions: i64 = payload.files.iter().map(|file| file.additions).sum();
    let total_deletions: i64 = payload.files.iter().map(|file| file.deletions).sum();
    let file_rows = payload
        .files
        .iter()
        .take(5)
        .map(|file| {
            format!(
                "<div class=\"flex items-start justify-between gap-3 rounded-md border bg-background px-3 py-2\">
                    <div class=\"min-w-0\">
                        <div class=\"truncate font-mono text-xs font-medium\">{path}</div>
                        <div class=\"mt-1 text-xs text-muted-foreground\">{status}</div>
                    </div>
                    <div class=\"flex shrink-0 items-center gap-2 text-xs\">
                        <span class=\"text-emerald-600 dark:text-emerald-400\">+{additions}</span>
                        <span class=\"text-rose-600 dark:text-rose-400\">-{deletions}</span>
                    </div>
                </div>",
                path = escape_html(&file.path),
                status = escape_html(&file.status),
                additions = file.additions,
                deletions = file.deletions,
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let more_files = if payload.files.len() > 5 {
        format!(
            "<div class=\"text-xs text-muted-foreground\">+{} more files in the full diff view</div>",
            payload.files.len() - 5
        )
    } else {
        String::new()
    };

    format!(
        "<section class=\"rounded-lg border p-4\">
            <div class=\"flex items-start justify-between gap-3\">
                <div>
                    <div class=\"text-sm font-medium\">Changed Files</div>
                    <div class=\"mt-1 text-xs text-muted-foreground\">{file_count} files, <span class=\"text-emerald-600 dark:text-emerald-400\">+{total_additions}</span>, <span class=\"text-rose-600 dark:text-rose-400\">-{total_deletions}</span></div>
                </div>
                <a href=\"/htmx/diff/{task_id}\" class=\"inline-flex items-center justify-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium\"><i class=\"fa-solid fa-code-compare\"></i>Diff</a>
            </div>
            <div class=\"mt-3 space-y-2\">
                {file_rows}
            </div>
            <div class=\"mt-3\">{more_files}</div>
        </section>",
        file_count = payload.files.len(),
        total_additions = total_additions,
        total_deletions = total_deletions,
        task_id = task.id,
        file_rows = file_rows,
        more_files = more_files,
    )
}

fn render_diff_file_list_item(file: &HtmxFileChange) -> String {
    let status_tone = match file.status.as_str() {
        "added" => "text-emerald-700 dark:text-emerald-300",
        "deleted" => "text-rose-700 dark:text-rose-300",
        _ => "text-blue-700 dark:text-blue-300",
    };

    format!(
        "<button
            type=\"button\"
            class=\"block w-full rounded-lg border px-3 py-2 text-left transition hover:border-primary hover:bg-primary/5\"
            :class=\"selectedPath === '{path}' ? 'border-primary bg-primary/10' : 'border-border'\"
            x-show=\"fileFilter === '' || '{path_lc}'.includes(fileFilter.toLowerCase())\"
            @click=\"selectedPath = '{path}'\"
        >
            <div class=\"truncate text-sm font-medium\">{path}</div>
            <div class=\"mt-1 flex items-center gap-2 text-xs\">
                <span class=\"{status_tone}\">{status}</span>
                <span class=\"text-emerald-600 dark:text-emerald-400\">+{additions}</span>
                <span class=\"text-rose-600 dark:text-rose-400\">-{deletions}</span>
            </div>
        </button>",
        path = escape_html(&file.path),
        path_lc = escape_html(&file.path.to_lowercase()),
        status = escape_html(&file.status),
        status_tone = status_tone,
        additions = file.additions,
        deletions = file.deletions,
    )
}

fn render_diff_file_panel(file: &HtmxFileChange) -> String {
    let path = escape_html(&file.path);
    let status = escape_html(&file.status);
    let old_content = file.old_content.as_deref().unwrap_or("");
    let new_content = file.new_content.as_deref().unwrap_or("");
    let body = match file.status.as_str() {
        "deleted" if old_content.is_empty() => {
            "<div class=\"flex h-full items-center justify-center text-sm text-muted-foreground\">File was deleted (content not available)</div>"
                .to_string()
        }
        "added" if new_content.is_empty() => {
            "<div class=\"flex h-full items-center justify-center text-sm text-muted-foreground\">New file (content not available)</div>"
                .to_string()
        }
        _ => {
            let diff_rows = compute_diff_rows(old_content, new_content);
            let split_view = render_split_diff_rows(&diff_rows);
            let hunk_header = render_git_hunk_header(old_content, new_content);
            let unified_view = render_unified_diff_rows(&diff_rows, &hunk_header);
            format!(
                "<div x-show=\"splitView\" class=\"grid gap-4 p-4 xl:grid-cols-2\">
                    <section class=\"min-h-[600px] rounded-lg border\">
                        <div class=\"border-b bg-muted/30 px-4 py-2 text-xs font-medium uppercase tracking-wide text-muted-foreground\">Before</div>
                        <div class=\"border-b bg-sky-500/10 px-4 py-2 font-mono text-xs text-sky-700 dark:text-sky-300\">{hunk_header}</div>
                        {split_before}
                    </section>
                    <section class=\"min-h-[600px] rounded-lg border\">
                        <div class=\"border-b bg-muted/30 px-4 py-2 text-xs font-medium uppercase tracking-wide text-muted-foreground\">After</div>
                        <div class=\"border-b bg-sky-500/10 px-4 py-2 font-mono text-xs text-sky-700 dark:text-sky-300\">{hunk_header}</div>
                        {split_after}
                    </section>
                </div>
                <div x-show=\"!splitView\" x-cloak class=\"space-y-4 p-4\">
                    <section class=\"rounded-lg border\">
                        <div class=\"border-b bg-muted/30 px-4 py-2 text-xs font-medium uppercase tracking-wide text-muted-foreground\">Unified diff</div>
                        {unified_view}
                    </section>
                </div>",
                split_before = split_view.before_html,
                split_after = split_view.after_html,
                unified_view = unified_view,
                hunk_header = hunk_header,
            )
        }
    };

    format!(
        "<article x-show=\"selectedPath === '{path}' && (fileFilter === '' || '{path_lc}'.includes(fileFilter.toLowerCase()))\" x-cloak class=\"h-full\">
            <div class=\"flex items-center justify-between border-b px-4 py-3\">
                <div class=\"min-w-0\">
                    <div class=\"truncate font-mono text-sm font-medium\">{path}</div>
                    <div class=\"mt-1 text-xs text-muted-foreground\">{status}</div>
                </div>
                <div class=\"flex items-center gap-3 text-xs\">
                    <span class=\"text-emerald-600 dark:text-emerald-400\">+{additions}</span>
                    <span class=\"text-rose-600 dark:text-rose-400\">-{deletions}</span>
                </div>
            </div>
            {body}
        </article>",
        path = path,
        path_lc = escape_html(&file.path.to_lowercase()),
        status = status,
        additions = file.additions,
        deletions = file.deletions,
        body = body,
    )
}

#[derive(Clone)]
enum DiffLineTone {
    Context,
    Added,
    Removed,
}

#[derive(Clone)]
struct DiffRow {
    old_line_number: Option<usize>,
    new_line_number: Option<usize>,
    old_html: String,
    new_html: String,
    old_tone: DiffLineTone,
    new_tone: DiffLineTone,
}

struct SplitDiffRender {
    before_html: String,
    after_html: String,
}

fn compute_diff_rows(old_content: &str, new_content: &str) -> Vec<DiffRow> {
    let old_lines = old_content.lines().map(str::to_string).collect::<Vec<_>>();
    let new_lines = new_content.lines().map(str::to_string).collect::<Vec<_>>();
    let ops = diff_line_ops(&old_lines, &new_lines);

    let mut rows = Vec::new();
    let mut old_line_number = 1usize;
    let mut new_line_number = 1usize;
    let mut index = 0usize;

    while index < ops.len() {
        match &ops[index] {
            LineOp::Equal(line) => {
                let escaped = escape_html(line);
                rows.push(DiffRow {
                    old_line_number: Some(old_line_number),
                    new_line_number: Some(new_line_number),
                    old_html: escaped.clone(),
                    new_html: escaped,
                    old_tone: DiffLineTone::Context,
                    new_tone: DiffLineTone::Context,
                });
                old_line_number += 1;
                new_line_number += 1;
                index += 1;
            }
            LineOp::Remove(old_line) => {
                if let Some(LineOp::Add(new_line)) = ops.get(index + 1) {
                    rows.push(DiffRow {
                        old_line_number: Some(old_line_number),
                        new_line_number: Some(new_line_number),
                        old_html: render_diff_line_with_highlight(
                            old_line,
                            Some(new_line),
                            "bg-rose-500/20 dark:bg-rose-500/25",
                        ),
                        new_html: render_diff_line_with_highlight(
                            new_line,
                            Some(old_line),
                            "bg-emerald-500/20 dark:bg-emerald-500/25",
                        ),
                        old_tone: DiffLineTone::Removed,
                        new_tone: DiffLineTone::Added,
                    });
                    old_line_number += 1;
                    new_line_number += 1;
                    index += 2;
                } else {
                    rows.push(DiffRow {
                        old_line_number: Some(old_line_number),
                        new_line_number: None,
                        old_html: escape_html(old_line),
                        new_html: String::new(),
                        old_tone: DiffLineTone::Removed,
                        new_tone: DiffLineTone::Context,
                    });
                    old_line_number += 1;
                    index += 1;
                }
            }
            LineOp::Add(new_line) => {
                rows.push(DiffRow {
                    old_line_number: None,
                    new_line_number: Some(new_line_number),
                    old_html: String::new(),
                    new_html: escape_html(new_line),
                    old_tone: DiffLineTone::Context,
                    new_tone: DiffLineTone::Added,
                });
                new_line_number += 1;
                index += 1;
            }
        }
    }

    if rows.is_empty() {
        rows.push(DiffRow {
            old_line_number: None,
            new_line_number: None,
            old_html: String::new(),
            new_html: String::new(),
            old_tone: DiffLineTone::Context,
            new_tone: DiffLineTone::Context,
        });
    }

    rows
}

fn render_diff_line_with_highlight(
    line: &str,
    counterpart: Option<&str>,
    highlight_class: &str,
) -> String {
    let Some(counterpart) = counterpart else {
        return escape_html(line);
    };

    if line == counterpart {
        return escape_html(line);
    }

    let prefix = common_prefix_len(line, counterpart);
    let suffix = common_suffix_len(&line[prefix..], &counterpart[prefix..]);
    let line_end = line.len().saturating_sub(suffix);

    let prefix_text = &line[..prefix];
    let changed_text = &line[prefix..line_end];
    let suffix_text = &line[line_end..];

    if changed_text.is_empty() {
        return escape_html(line);
    }

    format!(
        "{}<span class=\"rounded px-0.5 {}\">{}</span>{}",
        escape_html(prefix_text),
        highlight_class,
        escape_html(changed_text),
        escape_html(suffix_text),
    )
}

fn common_prefix_len(left: &str, right: &str) -> usize {
    left.chars()
        .zip(right.chars())
        .take_while(|(l, r)| l == r)
        .map(|(ch, _)| ch.len_utf8())
        .sum()
}

fn common_suffix_len(left: &str, right: &str) -> usize {
    left.chars()
        .rev()
        .zip(right.chars().rev())
        .take_while(|(l, r)| l == r)
        .map(|(ch, _)| ch.len_utf8())
        .sum()
}

enum LineOp {
    Equal(String),
    Remove(String),
    Add(String),
}

fn diff_line_ops(old_lines: &[String], new_lines: &[String]) -> Vec<LineOp> {
    let old_len = old_lines.len();
    let new_len = new_lines.len();
    let mut lcs = vec![vec![0usize; new_len + 1]; old_len + 1];

    for i in (0..old_len).rev() {
        for j in (0..new_len).rev() {
            lcs[i][j] = if old_lines[i] == new_lines[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    let mut ops = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < old_len && j < new_len {
        if old_lines[i] == new_lines[j] {
            ops.push(LineOp::Equal(old_lines[i].clone()));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            ops.push(LineOp::Remove(old_lines[i].clone()));
            i += 1;
        } else {
            ops.push(LineOp::Add(new_lines[j].clone()));
            j += 1;
        }
    }

    while i < old_len {
        ops.push(LineOp::Remove(old_lines[i].clone()));
        i += 1;
    }

    while j < new_len {
        ops.push(LineOp::Add(new_lines[j].clone()));
        j += 1;
    }

    ops
}

fn render_split_diff_rows(rows: &[DiffRow]) -> SplitDiffRender {
    let before_rows = rows
        .iter()
        .map(|row| render_split_side_row(row.old_line_number, &row.old_html, &row.old_tone))
        .collect::<Vec<_>>()
        .join("");
    let after_rows = rows
        .iter()
        .map(|row| render_split_side_row(row.new_line_number, &row.new_html, &row.new_tone))
        .collect::<Vec<_>>()
        .join("");

    SplitDiffRender {
        before_html: format!(
            "<div class=\"overflow-x-auto\" data-line-count=\"{}\">{}</div>",
            rows.len(),
            before_rows
        ),
        after_html: format!(
            "<div class=\"overflow-x-auto\" data-line-count=\"{}\">{}</div>",
            rows.len(),
            after_rows
        ),
    }
}

fn render_split_side_row(
    line_number: Option<usize>,
    content_html: &str,
    tone: &DiffLineTone,
) -> String {
    let (row_class, sign, sign_class) = match tone {
        DiffLineTone::Context => (
            "text-slate-600 dark:text-slate-300",
            "&middot;",
            "text-muted-foreground/70",
        ),
        DiffLineTone::Added => (
            "bg-emerald-500/10 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300",
            "+",
            "text-emerald-700 dark:text-emerald-300",
        ),
        DiffLineTone::Removed => (
            "bg-rose-500/10 text-rose-700 dark:bg-rose-500/15 dark:text-rose-300",
            "&minus;",
            "text-rose-700 dark:text-rose-300",
        ),
    };

    if line_number.is_none() && content_html.is_empty() {
        return "<div class=\"grid grid-cols-[auto_auto_1fr] gap-3 px-4 py-1.5 font-mono text-xs leading-6 bg-muted/20 text-muted-foreground/60\">
                <span class=\"w-8 text-right text-muted-foreground/60\"></span>
                <span>&middot;</span>
                <span class=\"whitespace-pre\"> </span>
            </div>"
            .to_string();
    }

    format!(
        "<div class=\"grid grid-cols-[auto_auto_1fr] gap-3 px-4 py-1.5 font-mono text-xs leading-6 {row_class}\">
            <span class=\"w-8 text-right text-muted-foreground/80\">{line_number}</span>
            <span class=\"{sign_class}\">{sign}</span>
            <span class=\"min-w-0 overflow-x-auto whitespace-pre\">{content}</span>
        </div>",
        row_class = row_class,
        line_number = line_number.map(|n| n.to_string()).unwrap_or_default(),
        sign_class = sign_class,
        sign = sign,
        content = if content_html.is_empty() { " ".to_string() } else { content_html.to_string() },
    )
}

fn render_git_hunk_header(old_content: &str, new_content: &str) -> String {
    let old_count = old_content.lines().count().max(1);
    let new_count = new_content.lines().count().max(1);
    format!("@@ -1,{} +1,{} @@", old_count, new_count)
}

fn render_unified_diff_rows(rows: &[DiffRow], hunk_header: &str) -> String {
    let rendered = rows
        .iter()
        .map(|row| {
            match (&row.old_tone, &row.new_tone) {
                (DiffLineTone::Context, DiffLineTone::Context) => render_unified_row(
                    row.old_line_number,
                    row.new_line_number,
                    "&middot;",
                    &row.new_html,
                    "text-slate-600 dark:text-slate-300",
                    "text-muted-foreground/70",
                ),
                (DiffLineTone::Removed, DiffLineTone::Added) => {
                    let removed = render_unified_row(
                        row.old_line_number,
                        None,
                        "&minus;",
                        &row.old_html,
                        "bg-rose-500/10 text-rose-700 dark:bg-rose-500/15 dark:text-rose-300",
                        "text-rose-700 dark:text-rose-300",
                    );
                    let added = render_unified_row(
                        None,
                        row.new_line_number,
                        "+",
                        &row.new_html,
                        "bg-emerald-500/10 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300",
                        "text-emerald-700 dark:text-emerald-300",
                    );
                    format!("{removed}{added}")
                }
                (DiffLineTone::Removed, _) => render_unified_row(
                    row.old_line_number,
                    None,
                    "&minus;",
                    &row.old_html,
                    "bg-rose-500/10 text-rose-700 dark:bg-rose-500/15 dark:text-rose-300",
                    "text-rose-700 dark:text-rose-300",
                ),
                (_, DiffLineTone::Added) => render_unified_row(
                    None,
                    row.new_line_number,
                    "+",
                    &row.new_html,
                    "bg-emerald-500/10 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300",
                    "text-emerald-700 dark:text-emerald-300",
                ),
                _ => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("");

    format!(
        "<div class=\"overflow-x-auto\">
            <div class=\"border-b bg-sky-500/10 px-4 py-2 font-mono text-xs text-sky-700 dark:text-sky-300\">{hunk_header}</div>
            {rendered}
        </div>"
    )
}

fn render_unified_row(
    old_line_number: Option<usize>,
    new_line_number: Option<usize>,
    sign: &str,
    content_html: &str,
    row_class: &str,
    sign_class: &str,
) -> String {
    format!(
        "<div class=\"grid grid-cols-[auto_auto_auto_1fr] gap-3 px-4 py-1.5 font-mono text-xs leading-6 {row_class}\">
            <span class=\"w-8 text-right text-muted-foreground/80\">{old_num}</span>
            <span class=\"w-8 text-right text-muted-foreground/80\">{new_num}</span>
            <span class=\"{sign_class}\">{sign}</span>
            <span class=\"min-w-0 overflow-x-auto whitespace-pre\">{content}</span>
        </div>",
        row_class = row_class,
        old_num = old_line_number.map(|n| n.to_string()).unwrap_or_default(),
        new_num = new_line_number.map(|n| n.to_string()).unwrap_or_default(),
        sign_class = sign_class,
        sign = sign,
        content = if content_html.is_empty() { " ".to_string() } else { content_html.to_string() },
    )
}

fn render_action_placeholders(task: &Task) -> String {
    let primary_action = match task.status {
        TaskStatus::Draft => "Start task",
        TaskStatus::Failed => "Retry task",
        TaskStatus::Review | TaskStatus::AwaitingReview | TaskStatus::PrCreated => "Create PR",
        _ => "Refresh task",
    };

    format!(
        "<button type=\"button\" class=\"w-full rounded-md bg-primary px-3 py-2 text-sm font-medium text-primary-foreground\">{primary_action}</button>
        <button type=\"button\" class=\"w-full rounded-md border px-3 py-2 text-sm font-medium\">Request changes</button>
        <button type=\"button\" class=\"w-full rounded-md border px-3 py-2 text-sm font-medium\">Open diff</button>"
    )
}

fn column_supports_quick_add(label: &str) -> bool {
    matches!(label, "To Do" | "In Progress")
}

fn column_default_intent(label: &str) -> &'static str {
    match label {
        "In Progress" => "start",
        _ => "draft",
    }
}

async fn load_provider_options(state: &AppState) -> Result<Vec<HtmxProviderOption>, AppError> {
    let detected = agent_detection_service::detect_installed_agents(Some(&state.db)).await;
    Ok(build_provider_options(&detected))
}

fn build_provider_options(detected: &[agent_detection_service::DetectedAgent]) -> Vec<HtmxProviderOption> {
    let catalog = [
        ("claude-code", "Claude Code"),
        ("codex", "Codex"),
        ("gemini", "Gemini"),
        ("copilot", "GitHub Copilot"),
        ("openrouter", "OpenRouter"),
        ("minimax", "MiniMax"),
    ];

    catalog
        .iter()
        .map(|(id, fallback_name)| {
            let detected_agent = detected.iter().find(|agent| agent.id == *id);
            let installed = detected_agent.map(|agent| agent.installed).unwrap_or(false);
            let authenticated = detected_agent.map(|agent| agent.authenticated).unwrap_or(false);
            let models = detected_agent
                .map(|agent| agent.models.clone())
                .unwrap_or_default();
            let enabled = if *id == "openrouter" || *id == "minimax" {
                installed && authenticated
            } else {
                installed
            };

            let disabled_reason = if enabled {
                None
            } else if !installed {
                Some("Not installed locally".to_string())
            } else if !authenticated {
                Some("Connect credentials in Settings".to_string())
            } else if models.is_empty() && (*id == "openrouter" || *id == "minimax") {
                Some("No models discovered yet".to_string())
            } else {
                Some("Unavailable".to_string())
            };

            HtmxProviderOption {
                id: (*id).to_string(),
                name: detected_agent
                    .map(|agent| agent.name.clone())
                    .unwrap_or_else(|| (*fallback_name).to_string()),
                enabled,
                disabled_reason,
                models,
            }
        })
        .collect()
}

fn provider_brand(provider_id: &str) -> (&'static str, &'static str) {
    match provider_id {
        "claude-code" => ("A", "bg-amber-500"),
        "codex" => ("C", "bg-emerald-500"),
        "gemini" => ("G", "bg-sky-500"),
        "copilot" => ("Co", "bg-slate-600"),
        "openrouter" => ("O", "bg-indigo-500"),
        "minimax" => ("M", "bg-rose-500"),
        _ => ("?", "bg-slate-400"),
    }
}

async fn load_settings_view(state: &AppState) -> Result<HtmxSettingsView, AppError> {
    let agent_options = load_provider_options(state).await?;
    let (default_agent_type, default_agent_model) = state
        .db
        .call(|conn| settings_service::get_default_agent(conn))
        .await?;

    let (
        openrouter_connected,
        openrouter_model,
        minimax_connected,
        minimax_model,
        github_connected,
        github_username,
        gitlab_connected,
        gitlab_username,
    ) = state
        .db
        .call(|conn| {
            let openrouter_connected =
                secrets_service::has_secret(conn, "ai_api_key", Some("openrouter"))?;
            let openrouter_meta = if openrouter_connected {
                secrets_service::get_secret_metadata(conn, "ai_api_key", Some("openrouter"))?
            } else {
                None
            };

            let minimax_connected =
                secrets_service::has_secret(conn, "ai_api_key", Some("minimax"))?;
            let minimax_meta = if minimax_connected {
                secrets_service::get_secret_metadata(conn, "ai_api_key", Some("minimax"))?
            } else {
                None
            };

            let github_connected =
                secrets_service::has_secret(conn, "github_token", Some("github"))?;
            let github_meta = if github_connected {
                secrets_service::get_secret_metadata(conn, "github_token", Some("github"))?
            } else {
                None
            };

            let gitlab_connected =
                secrets_service::has_secret(conn, "gitlab_token", Some("gitlab"))?;
            let gitlab_meta = if gitlab_connected {
                secrets_service::get_secret_metadata(conn, "gitlab_token", Some("gitlab"))?
            } else {
                None
            };

            Ok((
                openrouter_connected,
                metadata_field(&openrouter_meta, "model"),
                minimax_connected,
                metadata_field(&minimax_meta, "model"),
                github_connected,
                metadata_field(&github_meta, "username"),
                gitlab_connected,
                metadata_field(&gitlab_meta, "username"),
            ))
        })
        .await?;

    Ok(HtmxSettingsView {
        default_agent_type,
        default_agent_model,
        agent_options,
        openrouter_connected,
        openrouter_model,
        minimax_connected,
        minimax_model,
        github_connected,
        github_username,
        github_oauth_configured: false,
        gitlab_connected,
        gitlab_username,
    })
}

fn load_mcp_config(state: &AppState) -> HtmxMcpConfig {
    HtmxMcpConfig {
        url: format!("http://localhost:{}/api/mcp", state.config.port),
        port: state.config.port,
    }
}

fn metadata_field(metadata_json: &Option<String>, field: &str) -> Option<String> {
    metadata_json.as_ref().and_then(|meta| {
        serde_json::from_str::<serde_json::Value>(meta)
            .ok()
            .and_then(|value| value.get(field).and_then(|item| item.as_str()).map(str::to_string))
    })
}

async fn connect_ai_provider(
    state: &AppState,
    provider: &str,
    api_key: &str,
    model: Option<&str>,
) -> Result<(), AppError> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        return Err(AppError::Validation("API key is required".to_string()));
    }

    let provider_owned = provider.to_string();
    let api_key_owned = api_key.to_string();
    let model_owned = model
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let metadata = provider_secret_metadata(provider, model_owned.as_deref());

    state
        .db
        .call(move |conn| {
            secrets_service::save_secret(
                conn,
                "ai_api_key",
                Some(&provider_owned),
                &api_key_owned,
                metadata.as_deref(),
            )
        })
        .await?;

    agent_detection_service::clear_agent_cache().await;
    Ok(())
}

async fn disconnect_ai_provider(state: &AppState, provider: &str) -> Result<(), AppError> {
    let provider_owned = provider.to_string();
    state
        .db
        .call(move |conn| secrets_service::delete_secret(conn, "ai_api_key", Some(&provider_owned)))
        .await?;
    agent_detection_service::clear_agent_cache().await;
    Ok(())
}

fn provider_secret_metadata(provider: &str, model: Option<&str>) -> Option<String> {
    let mut metadata = serde_json::Map::new();
    metadata.insert("modelName".to_string(), serde_json::json!(provider));
    metadata.insert(
        "modelDescription".to_string(),
        serde_json::json!(format!("{provider} API key")),
    );
    if let Some(model) = model {
        metadata.insert("model".to_string(), serde_json::json!(model));
    }
    serde_json::to_string(&metadata).ok()
}

async fn render_settings_fragment(
    state: &AppState,
    notice: Option<(&'static str, &'static str)>,
) -> Result<Html<String>, AppError> {
    let view = load_settings_view(state).await?;
    let mcp_config = load_mcp_config(state);
    Ok(Html(render_settings_page_content_with_notice(
        &view,
        &mcp_config.url,
        notice,
    )))
}

fn render_settings_page_content(view: &HtmxSettingsView, mcp_url: &str) -> String {
    render_settings_page_content_with_notice(view, mcp_url, None)
}

fn render_settings_page_content_with_notice(
    view: &HtmxSettingsView,
    mcp_url: &str,
    notice: Option<(&str, &str)>,
) -> String {
    let enabled_agents: Vec<&HtmxProviderOption> =
        view.agent_options.iter().filter(|option| option.enabled).collect();
    let selected_agent = view
        .default_agent_type
        .as_deref()
        .filter(|candidate| enabled_agents.iter().any(|option| option.id == *candidate))
        .or_else(|| enabled_agents.first().map(|option| option.id.as_str()))
        .unwrap_or("");
    let provider_models = serde_json::to_string(
        &enabled_agents
            .iter()
            .map(|option| {
                (
                    option.id.clone(),
                    option.models.iter().map(|model| model.id.clone()).collect::<Vec<_>>(),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>(),
    )
    .unwrap_or_else(|_| "{}".to_string());
    let agent_options = enabled_agents
        .iter()
        .map(|option| {
            format!(
                "<option value=\"{id}\">{name}</option>",
                id = escape_html(&option.id),
                name = escape_html(&option.name),
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let agent_model_inputs = enabled_agents
        .iter()
        .map(|option| {
            let options = option
                .models
                .iter()
                .map(|model| {
                    format!(
                        "<option value=\"{id}\">{name}</option>",
                        id = escape_html(&model.id),
                        name = escape_html(&model.name),
                    )
                })
                .collect::<Vec<_>>()
                .join("");
            format!(
                "<template x-if=\"selectedProvider === '{id}'\">
                    <select name=\"default_agent_model\" class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" x-model=\"selectedModel\">
                        {options}
                    </select>
                </template>",
                id = escape_html(&option.id),
                options = options,
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let notice_markup = notice.map(|(tone, message)| {
        let classes = if tone == "success" {
            "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
        } else {
            "border-rose-500/30 bg-rose-500/10 text-rose-700 dark:text-rose-300"
        };
        format!(
            "<div class=\"rounded-lg border p-4 text-sm {classes}\"><span class=\"inline-flex items-center gap-2\">{icon}{message}</span></div>",
            icon = if tone == "success" {
                "<i class=\"fa-solid fa-circle-check\"></i>"
            } else {
                "<i class=\"fa-solid fa-circle-exclamation\"></i>"
            },
            message = escape_html(message),
        )
    }).unwrap_or_default();
    let openrouter_status = if view.openrouter_connected {
        format!(
            "Connected{}",
            view.openrouter_model
                .as_ref()
                .map(|model| format!(" / {}", escape_html(model)))
                .unwrap_or_default()
        )
    } else {
        "Not connected".to_string()
    };
    let minimax_status = if view.minimax_connected {
        format!(
            "Connected{}",
            view.minimax_model
                .as_ref()
                .map(|model| format!(" / {}", escape_html(model)))
                .unwrap_or_default()
        )
    } else {
        "Not connected".to_string()
    };
    let github_status = if view.github_connected {
        format!(
            "Connected{}",
            view.github_username
                .as_ref()
                .map(|username| format!(" as {}", escape_html(username)))
                .unwrap_or_default()
        )
    } else {
        "Not connected".to_string()
    };
    let gitlab_status = if view.gitlab_connected {
        format!(
            "Connected{}",
            view.gitlab_username
                .as_ref()
                .map(|username| format!(" as {}", escape_html(username)))
                .unwrap_or_default()
        )
    } else {
        "Not connected".to_string()
    };
    let openrouter_card = format!(
        "<div class=\"rounded-lg border p-5\">
            <div class=\"flex items-start justify-between gap-4\">
                <div>
                    <h3 class=\"inline-flex items-center gap-2 text-base font-semibold\"><i class=\"fa-solid fa-route text-muted-foreground\"></i>OpenRouter</h3>
                    <p class=\"mt-1 text-sm text-muted-foreground\">Save an API key into Rust secret storage. Model discovery follows the backend agent detection path.</p>
                </div>
                <span class=\"rounded-full border px-3 py-1 text-xs font-medium\">{openrouter_status}</span>
            </div>
            <form class=\"mt-5 grid gap-4 md:grid-cols-[1fr_1fr_auto] md:items-end\" hx-post=\"/htmx/settings/openrouter/connect\" hx-target=\"#settings-page\" hx-swap=\"outerHTML\">
                <div class=\"space-y-2\">
                    <label class=\"inline-flex items-center gap-2 text-sm font-medium\"><i class=\"fa-solid fa-key text-muted-foreground\"></i>API key</label>
                    <input type=\"password\" name=\"api_key\" class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" placeholder=\"sk-or-...\" />
                </div>
                <div class=\"space-y-2\">
                    <label class=\"inline-flex items-center gap-2 text-sm font-medium\"><i class=\"fa-solid fa-cube text-muted-foreground\"></i>Preferred model</label>
                    <input type=\"text\" name=\"model\" class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" placeholder=\"Optional\" value=\"{openrouter_model}\" />
                </div>
                <div class=\"flex gap-3 md:justify-end\">
                    <button type=\"submit\" class=\"inline-flex items-center gap-2 rounded-md bg-primary px-4 py-2 text-sm font-medium text-primary-foreground\"><i class=\"fa-solid fa-floppy-disk\"></i>Save key</button>
                    <button type=\"button\" class=\"inline-flex items-center gap-2 rounded-md border px-4 py-2 text-sm font-medium\" hx-post=\"/htmx/settings/openrouter/disconnect\" hx-target=\"#settings-page\" hx-swap=\"outerHTML\"><i class=\"fa-solid fa-link-slash\"></i>Disconnect</button>
                </div>
            </form>
        </div>",
        openrouter_status = openrouter_status,
        openrouter_model = escape_html(view.openrouter_model.as_deref().unwrap_or("")),
    );
    let minimax_card = format!(
        "<div class=\"rounded-lg border p-5\">
            <div class=\"flex items-start justify-between gap-4\">
                <div>
                    <h3 class=\"inline-flex items-center gap-2 text-base font-semibold\"><i class=\"fa-solid fa-bolt text-muted-foreground\"></i>MiniMax</h3>
                    <p class=\"mt-1 text-sm text-muted-foreground\">Save a MiniMax API key into Rust secret storage for task execution.</p>
                </div>
                <span class=\"rounded-full border px-3 py-1 text-xs font-medium\">{minimax_status}</span>
            </div>
            <form class=\"mt-5 grid gap-4 md:grid-cols-[1fr_1fr_auto] md:items-end\" hx-post=\"/htmx/settings/minimax/connect\" hx-target=\"#settings-page\" hx-swap=\"outerHTML\">
                <div class=\"space-y-2\">
                    <label class=\"inline-flex items-center gap-2 text-sm font-medium\"><i class=\"fa-solid fa-key text-muted-foreground\"></i>API key</label>
                    <input type=\"password\" name=\"api_key\" class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" placeholder=\"Enter MiniMax key\" />
                </div>
                <div class=\"space-y-2\">
                    <label class=\"inline-flex items-center gap-2 text-sm font-medium\"><i class=\"fa-solid fa-cube text-muted-foreground\"></i>Preferred model</label>
                    <input type=\"text\" name=\"model\" class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" placeholder=\"Optional\" value=\"{minimax_model}\" />
                </div>
                <div class=\"flex gap-3 md:justify-end\">
                    <button type=\"submit\" class=\"inline-flex items-center gap-2 rounded-md bg-primary px-4 py-2 text-sm font-medium text-primary-foreground\"><i class=\"fa-solid fa-floppy-disk\"></i>Save key</button>
                    <button type=\"button\" class=\"inline-flex items-center gap-2 rounded-md border px-4 py-2 text-sm font-medium\" hx-post=\"/htmx/settings/minimax/disconnect\" hx-target=\"#settings-page\" hx-swap=\"outerHTML\"><i class=\"fa-solid fa-link-slash\"></i>Disconnect</button>
                </div>
            </form>
        </div>",
        minimax_status = minimax_status,
        minimax_model = escape_html(view.minimax_model.as_deref().unwrap_or("")),
    );
    let github_card = format!(
        "<div class=\"rounded-lg border p-5\">
            <div class=\"flex items-start justify-between gap-4\">
                <div>
                    <h3 class=\"inline-flex items-center gap-2 text-base font-semibold\"><i class=\"fa-brands fa-github text-muted-foreground\"></i>GitHub</h3>
                    <p class=\"mt-1 text-sm text-muted-foreground\">Visible for parity. GitHub OAuth is not yet active on the Rust HTMX flow.</p>
                </div>
                <span class=\"rounded-full border px-3 py-1 text-xs font-medium\">{github_status}</span>
            </div>
            <div class=\"mt-4 rounded-lg border border-dashed p-4 text-sm text-muted-foreground\">
                {github_oauth_copy}
            </div>
        </div>",
        github_status = github_status,
        github_oauth_copy = if view.github_oauth_configured {
            "GitHub OAuth is configured on the backend."
        } else {
            "GitHub OAuth is not yet active on the Rust HTMX flow. Keep using the React side for OAuth until the backend path is implemented."
        },
    );
    let gitlab_card = format!(
        "<div class=\"rounded-lg border p-5\">
            <div class=\"flex items-start justify-between gap-4\">
                <div>
                    <h3 class=\"inline-flex items-center gap-2 text-base font-semibold\"><i class=\"fa-brands fa-gitlab text-muted-foreground\"></i>GitLab</h3>
                    <p class=\"mt-1 text-sm text-muted-foreground\">GitLab connection state comes directly from stored Rust secrets.</p>
                </div>
                <span class=\"rounded-full border px-3 py-1 text-xs font-medium\">{gitlab_status}</span>
            </div>
            <div class=\"mt-4 text-sm text-muted-foreground\">Credential management for GitLab is still handled outside this HTMX page.</div>
        </div>",
        gitlab_status = gitlab_status,
    );

    SettingsPageTemplate {
        notice_markup: &notice_markup,
        selected_agent: &escape_html(selected_agent),
        selected_model: &escape_html(view.default_agent_model.as_deref().unwrap_or("")),
        provider_models_json: &provider_models,
        agent_options_html: &agent_options,
        agent_model_inputs_html: &agent_model_inputs,
        openrouter_card_html: &openrouter_card,
        minimax_card_html: &minimax_card,
        github_card_html: &github_card,
        gitlab_card_html: &gitlab_card,
        mcp_url: &escape_html(mcp_url),
    }
    .render()
    .unwrap_or_else(|_| "<div id=\"settings-page\"></div>".to_string())
}

fn render_mcp_setup_page_content(config: &HtmxMcpConfig) -> String {
    let platforms = [
        ("claude-code", "Claude Code"),
        ("cursor", "Cursor"),
        ("vscode", "VS Code"),
        ("windsurf", "Windsurf"),
        ("codex-cli", "Codex CLI"),
        ("gemini-cli", "Gemini CLI"),
    ];

    let tabs = platforms
        .iter()
        .map(|(id, label)| {
            format!(
                "<button type=\"button\" class=\"rounded-full border px-3 py-1.5 text-sm\" :class=\"tab === '{id}' ? 'bg-primary text-primary-foreground border-primary' : 'bg-background'\" @click=\"tab = '{id}'\">{label}</button>",
                id = id,
                label = label,
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let panels = platforms
        .iter()
        .map(|(id, label)| {
            let snippet = format!(
                "{{\n  \"mcpServers\": {{\n    \"agent-board\": {{\n      \"url\": \"{}\",\n      \"transport\": \"http\"\n    }}\n  }}\n}}",
                config.url
            );
            format!(
                "<section x-show=\"tab === '{id}'\" x-cloak class=\"rounded-xl border bg-card p-6 shadow-sm\">
                    <div class=\"flex items-start justify-between gap-4\">
                        <div>
                            <h2 class=\"text-lg font-semibold\">{label}</h2>
                            <p class=\"mt-1 text-sm text-muted-foreground\">Copy this MCP configuration snippet into your {label} config.</p>
                        </div>
                        <button
                            type=\"button\"
                            class=\"rounded-md border px-3 py-2 text-sm font-medium\"
                            data-snippet=\"{escaped_snippet}\"
                            @click=\"copySnippet($el.dataset.snippet)\"
                        >
                            <span x-show=\"copiedTab !== '{id}'\">Copy snippet</span>
                            <span x-show=\"copiedTab === '{id}'\" x-cloak>Copied</span>
                        </button>
                    </div>
                    <pre class=\"mt-4 overflow-x-auto rounded-lg bg-muted p-4 text-xs\"><code>{escaped_snippet}</code></pre>
                </section>",
                id = id,
                label = label,
                escaped_snippet = escape_html(&snippet),
            )
        })
        .collect::<Vec<_>>()
        .join("");

    McpSetupPageTemplate {
        url: &escape_html(&config.url),
        port: config.port,
        tabs_html: &tabs,
        panels_html: &panels,
    }
    .render()
    .unwrap_or_else(|_| "<div class=\"space-y-6\"></div>".to_string())
}

async fn load_repositories(state: &AppState) -> Result<Vec<Repository>, AppError> {
    state.db
        .call(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT r.*, \
                        (SELECT COUNT(*) FROM tasks t \
                        WHERE t.repository_id = r.id \
                        AND t.status NOT IN ('done', 'archived')) as active_tasks_count \
                    FROM repositories r \
                    ORDER BY r.created_at DESC",
                )
                .map_err(AppError::Database)?;

            let rows = stmt
                .query_map([], |row| {
                    let detected_stack_json: String = row
                        .get::<_, String>("detected_stack")
                        .unwrap_or_else(|_| "{}".to_string());
                    let learned_patterns_json: String = row
                        .get::<_, String>("learned_patterns")
                        .unwrap_or_else(|_| "[]".to_string());

                    Ok(Repository {
                        id: row.get("id").unwrap_or_default(),
                        name: row.get("name").unwrap_or_default(),
                        url: row.get("url").unwrap_or_default(),
                        default_branch: row
                            .get("default_branch")
                            .unwrap_or_else(|_| "main".to_string()),
                        detected_stack: serde_json::from_str(&detected_stack_json).unwrap_or_default(),
                        conventions: row.get("conventions").unwrap_or_default(),
                        learned_patterns: serde_json::from_str(&learned_patterns_json).unwrap_or_default(),
                        active_tasks_count: row.get("active_tasks_count").unwrap_or(0),
                        created_at: row.get("created_at").unwrap_or_default(),
                        updated_at: row.get("updated_at").unwrap_or_default(),
                    })
                })
                .map_err(AppError::Database)?;

            let mut repos = Vec::new();
            for row in rows {
                repos.push(row.map_err(AppError::Database)?);
            }
            Ok(repos)
        })
        .await
}

async fn load_git_provider_status(state: &AppState) -> Result<(bool, bool), AppError> {
    state.db
        .call(|conn| {
            let github = secrets_service::has_secret(conn, "github_token", Some("github"))?;
            let gitlab = secrets_service::has_secret(conn, "gitlab_token", Some("gitlab"))?;
            Ok((github, gitlab))
        })
        .await
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn render_create_task_form(
    selected_repo: Option<&Repository>,
    providers: &[HtmxProviderOption],
    default_agent_type: Option<&str>,
    default_agent_model: Option<&str>,
) -> String {
    let Some(repo) = selected_repo else {
        return "<section class=\"rounded-xl border border-dashed bg-card p-4 text-sm text-muted-foreground\">Select a repository to create a task from the HTMX board.</section>".to_string();
    };

    let enabled_providers: Vec<&HtmxProviderOption> =
        providers.iter().filter(|provider| provider.enabled).collect();
    let initial_provider = default_agent_type
        .filter(|candidate| enabled_providers.iter().any(|provider| provider.id == *candidate))
        .or_else(|| enabled_providers.first().map(|provider| provider.id.as_str()))
        .unwrap_or("");
    let initial_model = enabled_providers
        .iter()
        .find(|provider| provider.id == initial_provider)
        .and_then(|provider| {
            default_agent_model
                .filter(|candidate| provider.models.iter().any(|model| model.id == *candidate))
                .or_else(|| provider.models.first().map(|model| model.id.as_str()))
        })
        .unwrap_or("");
    let provider_options = enabled_providers
        .iter()
        .map(|provider| {
            format!(
                "<button
                    type=\"button\"
                    class=\"flex w-full items-center gap-3 px-3 py-2 text-left text-sm hover:bg-muted\"
                    @click=\"selectProvider('{id}')\"
                >
                    <span class=\"inline-flex h-6 min-w-6 items-center justify-center rounded-full text-[10px] font-semibold text-white\" :class=\"providerTone('{id}')\">{glyph}</span>
                    <span>{name}</span>
                </button>",
                id = escape_html(&provider.id),
                glyph = escape_html(provider_brand(&provider.id).0),
                name = escape_html(&provider.name),
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let provider_models_json = serde_json::to_string(
        &enabled_providers
            .iter()
            .copied()
            .map(|provider| {
                (
                    provider.id.clone(),
                    provider.models.iter().map(|model| model.id.clone()).collect::<Vec<_>>(),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>(),
    )
    .unwrap_or_else(|_| "{}".to_string());
    let provider_models = enabled_providers
        .iter()
        .map(|provider| {
            let model_options = provider
                .models
                .iter()
                .map(|model| {
                    format!(
                        "<option value=\"{id}\">{name}</option>",
                        id = escape_html(&model.id),
                        name = escape_html(&model.name),
                    )
                })
                .collect::<Vec<_>>()
                .join("");
            format!(
                "<template x-if=\"selectedProvider === '{id}'\">
                    <select name=\"agent_model\" class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm\" x-model=\"selectedModel\">
                        {model_options}
                    </select>
                </template>",
                id = escape_html(&provider.id),
                model_options = model_options,
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let provider_names_json = serde_json::to_string(
        &enabled_providers
            .iter()
            .copied()
            .map(|provider| (provider.id.clone(), provider.name.clone()))
            .collect::<std::collections::BTreeMap<_, _>>(),
    )
    .unwrap_or_else(|_| "{}".to_string());

    format!(
        "<section
            x-data='createTaskModalController(\"{repo_id}\", \"{initial_provider}\", \"{initial_model}\", {provider_models_json})'
            x-init=\"init()\"
            @htmx-open-create-modal.window=\"openCreateModal($event.detail.intent, $event.detail.label)\"
            class=\"mb-4 flex items-center justify-between gap-4 rounded-xl border bg-card px-4 py-3 shadow-sm\"
        >
            <div class=\"min-w-0\">
                <div class=\"text-[11px] font-medium uppercase tracking-[0.16em] text-muted-foreground\">Current repo</div>
                <div class=\"truncate text-sm font-semibold\">{repo_name}</div>
            </div>
            <button type=\"button\" class=\"inline-flex items-center justify-center rounded-full border border-border bg-background px-3 py-2 text-sm font-medium text-foreground shadow-sm transition hover:border-slate-400 hover:bg-muted\" @click=\"openCreateModal('draft', 'Board')\">New Task</button>
            <div
                x-cloak
                x-show=\"createModalOpen\"
                class=\"fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4\"
                @keydown.escape.window=\"closeCreateModal()\"
            >
                <div class=\"absolute inset-0\" @click=\"closeCreateModal()\"></div>
                <div class=\"relative z-10 flex max-h-[85vh] w-full max-w-xl flex-col overflow-visible rounded-2xl border bg-card shadow-2xl\">
                    <div class=\"flex items-start justify-between border-b px-5 py-4\">
                        <div>
                            <h2 class=\"text-lg font-semibold\">New Task</h2>
                            <p class=\"mt-1 text-sm text-muted-foreground\">For <span class=\"font-medium text-foreground\">{repo_name}</span><span x-show=\"quickAddLabel && quickAddLabel !== 'Board'\"> in <span class=\"font-medium text-foreground\" x-text=\"quickAddLabel\"></span></span></p>
                        </div>
                        <button type=\"button\" class=\"rounded-md border px-2 py-1 text-sm\" @click=\"closeCreateModal()\">Close</button>
                    </div>
                    <form class=\"flex min-h-0 flex-1 flex-col\" hx-post=\"/htmx/tasks\" hx-target=\"#board-shell\" hx-swap=\"outerHTML\" hx-on::after-request=\"if (event.detail.successful) {{ closeCreateModal(); $event.target.reset(); }}\">
                        <input type=\"hidden\" name=\"repository_id\" value=\"{repo_id}\">
                        <input type=\"hidden\" name=\"intent\" x-ref=\"intentInput\" value=\"draft\">
                        <input type=\"hidden\" name=\"agent_type\" :value=\"selectedProvider\">
                        <div class=\"min-h-0 flex-1 space-y-4 px-5 py-4\">
                            <div class=\"space-y-2\">
                                <label class=\"block text-sm font-medium\">What should the agent build?</label>
                                <textarea name=\"user_input\" rows=\"7\" class=\"w-full rounded-md border border-border bg-background px-3 py-2 text-sm leading-6\" placeholder=\"Describe the task...\" required></textarea>
                                <div class=\"space-y-1 text-xs text-muted-foreground\">
                                    <p><span class=\"font-medium text-foreground\">Markdown supported.</span> Use headings, bullets, checklists, and fenced code blocks.</p>
                                    <p><code class=\"rounded bg-muted px-1 py-0.5\">## Goal</code> <code class=\"rounded bg-muted px-1 py-0.5\">- Requirements</code> <code class=\"rounded bg-muted px-1 py-0.5\">```ts</code></p>
                                </div>
                            </div>
                            <div class=\"grid gap-4 md:grid-cols-2\">
                                <div class=\"space-y-2\">
                                    <label class=\"block text-sm font-medium\">Provider</label>
                                    <div class=\"relative\">
                                        <button type=\"button\" class=\"flex w-full items-center justify-between rounded-md border border-border bg-background px-3 py-2 text-sm\" @click=\"toggleProviderMenu()\">
                                            <span class=\"flex items-center gap-3\">
                                                <span class=\"inline-flex h-6 min-w-6 items-center justify-center rounded-full text-[10px] font-semibold text-white\" :class=\"providerTone(selectedProvider)\" x-text=\"providerGlyph(selectedProvider)\"></span>
                                                <span x-text='({provider_names_json})[selectedProvider] || \"Select provider\"'></span>
                                            </span>
                                            <span class=\"text-xs text-muted-foreground\">▾</span>
                                        </button>
                                        <div x-cloak x-show=\"providerMenuOpen\" @click.outside=\"providerMenuOpen = false\" class=\"absolute z-30 mt-2 max-h-60 overflow-y-auto w-full rounded-md border bg-card shadow-lg\">
                                            {provider_options}
                                        </div>
                                    </div>
                                </div>
                                <div class=\"space-y-2\">
                                    <label class=\"block text-sm font-medium\">Model</label>
                                    {provider_models}
                                    <div x-show=\"!hasModelsForSelectedProvider()\" class=\"rounded-md border border-dashed p-3 text-xs text-muted-foreground\">
                                        The selected provider has no discovered models. The backend default will be used if supported.
                                    </div>
                                </div>
                            </div>
                        </div>
                        <div class=\"flex justify-end gap-3 border-t px-5 py-4\">
                            <button type=\"button\" class=\"rounded-md border px-3 py-2 text-sm font-medium\" @click=\"closeCreateModal()\">Cancel</button>
                            <button type=\"submit\" class=\"rounded-md border px-3 py-2 text-sm font-medium\" @click=\"$refs.intentInput.value='draft'\">Create task</button>
                            <button type=\"submit\" class=\"rounded-md bg-primary px-3 py-2 text-sm font-medium text-primary-foreground\" @click=\"$refs.intentInput.value='start'\">Create and start</button>
                        </div>
                    </form>
                </div>
            </div>
        </section>",
        repo_name = escape_html(&repo.name),
        repo_id = escape_html(&repo.id),
        initial_provider = escape_html(initial_provider),
        initial_model = escape_html(initial_model),
        provider_options = provider_options,
        provider_models = provider_models,
        provider_names_json = provider_names_json,
        provider_models_json = provider_models_json,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::repository::DetectedStack;

    fn sample_repo() -> Repository {
        Repository {
            id: "repo-1".to_string(),
            name: "agent-board".to_string(),
            url: "file:///tmp/agent-board".to_string(),
            default_branch: "main".to_string(),
            detected_stack: DetectedStack::default(),
            conventions: String::new(),
            learned_patterns: Vec::new(),
            active_tasks_count: 0,
            created_at: "2026-03-19T00:00:00Z".to_string(),
            updated_at: "2026-03-19T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn render_layout_includes_required_client_assets() {
        let html = render_layout("Board", "/htmx/board", "<main>content</main>");

        assert!(html.contains("https://unpkg.com/htmx.org"));
        assert!(html.contains("https://unpkg.com/htmx-ext-sse"));
        assert!(html.contains("https://unpkg.com/alpinejs"));
        assert!(html.contains("https://cdn.tailwindcss.com"));
        assert!(html.contains("diff2html.min.css"));
        assert!(html.contains("diff2html-ui-slim.min.js"));
        assert!(html.contains("Agent Board"));
        assert!(html.contains("<main>content</main>"));
    }

    #[test]
    fn render_layout_marks_active_navigation_item() {
        let html = render_layout("Repos", "/htmx/repos", "<main>repos</main>");

        assert!(html.contains("href=\"/htmx/repos\""));
        assert!(html.contains("data-current=\"true\""));
    }

    #[test]
    fn board_column_label_maps_review_statuses_to_review_column() {
        assert_eq!(board_column_label("review"), "In Review");
        assert_eq!(board_column_label("awaiting_review"), "In Review");
        assert_eq!(board_column_label("pr_created"), "In Review");
    }

    #[test]
    fn column_to_task_status_maps_kanban_columns() {
        assert_eq!(column_to_task_status("todo"), Some(TaskStatus::Draft));
        assert_eq!(column_to_task_status("inProgress"), Some(TaskStatus::InProgress));
        assert_eq!(column_to_task_status("inReview"), Some(TaskStatus::Review));
        assert_eq!(column_to_task_status("done"), Some(TaskStatus::Done));
        assert_eq!(column_to_task_status("failed"), Some(TaskStatus::Failed));
        assert_eq!(column_to_task_status("canceled"), Some(TaskStatus::Canceled));
        assert_eq!(column_to_task_status("unknown"), None);
    }

    #[test]
    fn render_create_task_form_posts_to_htmx_task_endpoint() {
        let html = render_create_task_form(
            Some(&sample_repo()),
            &sample_provider_options(),
            Some("codex"),
            Some("gpt-5.3-codex"),
        );

        assert!(html.contains("hx-post=\"/htmx/tasks\""));
        assert!(html.contains("createTaskModalController("));
        assert!(html.contains("Provider"));
        assert!(html.contains("Model"));
        assert!(html.contains("Create and start"));
        assert!(html.contains("max-h-[85vh]"));
        assert!(html.contains("toggleProviderMenu()"));
        assert!(html.contains("selectProvider("));
        assert!(html.contains("providerGlyph(selectedProvider)"));
        assert!(html.contains("name=\"repository_id\""));
        assert!(html.contains("value=\"repo-1\""));
        assert!(html.contains("name=\"user_input\""));
        assert!(html.contains("rows=\"7\""));
        assert!(html.contains("Markdown supported"));
        assert!(html.contains("Use headings, bullets, checklists, and fenced code blocks"));
        assert!(html.contains("name=\"agent_type\""));
        assert!(html.contains("name=\"intent\""));
        assert!(!html.contains("Provider availability"));
    }

    #[test]
    fn render_create_task_form_requires_repo_selection_when_missing() {
        let html = render_create_task_form(None, &sample_provider_options(), None, None);

        assert!(html.contains("Select a repository"));
        assert!(!html.contains("hx-post=\"/htmx/tasks\""));
    }

    #[test]
    fn render_create_task_form_only_shows_usable_providers() {
        let html = render_create_task_form(
            Some(&sample_repo()),
            &sample_provider_options(),
            Some("codex"),
            Some("gpt-5.3-codex"),
        );

        assert!(html.contains(">Codex<"));
        assert!(html.contains(">GitHub Copilot<"));
        assert!(!html.contains("Claude Code"));
        assert!(!html.contains("OpenRouter"));
        assert!(!html.contains("Not installed locally"));
        assert!(!html.contains("flex flex-wrap gap-2"));
    }

    #[test]
    fn render_create_task_form_keeps_provider_menu_visible_inside_modal() {
        let html = render_create_task_form(
            Some(&sample_repo()),
            &sample_provider_options(),
            Some("codex"),
            Some("gpt-5.3-codex"),
        );

        assert!(html.contains("overflow-visible rounded-2xl border bg-card shadow-2xl"));
        assert!(html.contains("space-y-4 px-5 py-4"));
        assert!(html.contains("max-h-60 overflow-y-auto"));
    }

    #[test]
    fn render_settings_page_content_includes_real_sections_and_forms() {
        let html = render_settings_page_content(&sample_settings_view(), "http://localhost:8080/api/mcp");

        assert!(html.contains("class=\"space-y-6\""));
        assert!(html.contains("Default agent"));
        assert!(html.contains("Connections"));
        assert!(html.contains("OpenRouter"));
        assert!(html.contains("MiniMax"));
        assert!(html.contains("GitHub"));
        assert!(html.contains("GitLab"));
        assert!(html.contains("MCP"));
        assert!(html.contains("hx-post=\"/htmx/settings/default-agent\""));
        assert!(html.contains("hx-post=\"/htmx/settings/openrouter/connect\""));
        assert!(html.contains("hx-post=\"/htmx/settings/minimax/connect\""));
    }

    #[test]
    fn render_settings_page_content_marks_github_as_stubbed() {
        let html = render_settings_page_content(&sample_settings_view(), "http://localhost:8080/api/mcp");

        assert!(html.contains("GitHub OAuth is not yet active on the Rust HTMX flow"));
        assert!(html.contains("Visible for parity"));
    }

    #[test]
    fn render_settings_page_content_uses_stacked_provider_layout_and_separate_mcp_card() {
        let html = render_settings_page_content(&sample_settings_view(), "http://localhost:8080/api/mcp");

        assert!(!html.contains("AI providers"));
        assert!(!html.contains("Source control"));
        assert!(html.contains("Connections"));
        assert!(html.contains("space-y-4"));
        assert!(html.contains("Conecta OpenRouter, MiniMax, GitHub o GitLab"));
        assert!(html.contains("rounded-lg border p-5"));
        assert!(html.contains("Open MCP Setup"));
    }

    #[test]
    fn render_mcp_setup_page_content_uses_live_config_and_copy_controls() {
        let html = render_mcp_setup_page_content(&HtmxMcpConfig {
            url: "http://localhost:8080/api/mcp".to_string(),
            port: 8080,
        });

        assert!(html.contains("class=\"space-y-6\""));
        assert!(html.contains("http://localhost:8080/api/mcp"));
        assert!(html.contains("Copy snippet"));
        assert!(html.contains("data-snippet="));
        assert!(html.contains("Claude Code"));
        assert!(html.contains("Codex CLI"));
    }

    #[test]
    fn render_board_column_cards_load_task_drawer_fragment() {
        let task = Task {
            id: "task-1".to_string(),
            title: "Build HTMX board".to_string(),
            description: "Implement the board".to_string(),
            repo_url: "file:///tmp/agent-board".to_string(),
            target_branch: "main".to_string(),
            context_files: Vec::new(),
            build_command: None,
            repository_id: Some("repo-1".to_string()),
            user_input: Some("Build HTMX board".to_string()),
            generated_spec: None,
            generated_spec_at: None,
            final_spec: None,
            spec_approved_at: None,
            was_spec_edited: false,
            branch_name: None,
            pr_number: None,
            agent_type: Some("codex".to_string()),
            agent_model: None,
            changes_data: None,
            conflict_files: None,
            base_commit: None,
            status: TaskStatus::Draft,
            pr_url: None,
            error: None,
            created_at: "2026-03-19T00:00:00Z".to_string(),
            updated_at: "2026-03-19T00:00:00Z".to_string(),
        };

        let html = render_board_column("todo", "To Do", &[task], true);

        assert!(html.contains("hx-get=\"/htmx/fragments/tasks/task-1\""));
        assert!(html.contains("hx-target=\"#task-drawer-panel\""));
        assert!(html.contains("@click=\"drawerOpen = true\""));
        assert!(html.contains("draggable=\"true\""));
        assert!(html.contains("@dragstart=\"handleDragStart('task-1')\""));
        assert!(html.contains("@drop.prevent=\"handleDrop('todo')\""));
    }

    #[test]
    fn render_board_column_shows_quick_add_only_for_actionable_columns() {
        let html = render_board_column("inProgress", "In Progress", &[], true);
        assert!(html.contains("title=\"Quick add task\""));
        assert!(html.contains(">+</button>"));
        assert!(html.contains("$dispatch('htmx-open-create-modal'"));

        let review_html = render_board_column("inReview", "In Review", &[], false);
        assert!(!review_html.contains("Quick add task"));
        let done_html = render_board_column("done", "Done", &[], false);
        assert!(!done_html.contains("Quick add task"));
    }

    #[test]
    fn render_task_actions_for_draft_uses_start_endpoint() {
        let mut task = sample_task();
        task.status = TaskStatus::Draft;

        let html = render_task_actions(&task);

        assert!(html.contains("hx-post=\"/htmx/tasks/task-1/start\""));
        assert!(html.contains("<span>Start</span>"));
    }

    #[test]
    fn render_task_actions_for_active_task_uses_cancel_endpoint() {
        let mut task = sample_task();
        task.status = TaskStatus::Planning;

        let html = render_task_actions(&task);

        assert!(html.contains("hx-post=\"/htmx/tasks/task-1/cancel\""));
        assert!(html.contains("<span>Cancel</span>"));
    }

    #[test]
    fn render_task_drawer_panel_initializes_realtime_stream() {
        let mut task = sample_task();
        task.status = TaskStatus::Planning;

        let html = render_task_drawer_panel(&task);

        assert!(html.contains("x-data=\"taskStream('task-1', 'planning')\""));
        assert!(html.contains("x-init=\"start()\""));
        assert!(html.contains("x-text=\"status\""));
        assert!(html.contains("Activity stream"));
        assert!(html.contains("x-for=\"item in streamItems\""));
        assert!(html.contains("@submit.prevent=\"sendChat()\""));
        assert!(html.contains("Send message"));
    }

    #[test]
    fn render_task_drawer_panel_includes_inline_changes_preview_when_available() {
        let mut task = sample_task();
        task.changes_data = Some(
            serde_json::json!({
                "files": [
                    {
                        "path": "src/app.ts",
                        "status": "modified",
                        "additions": 12,
                        "deletions": 4,
                        "oldContent": "const app = 'v1';\n",
                        "newContent": "const app = 'v2';\n"
                    }
                ]
            })
            .to_string(),
        );

        let html = render_task_drawer_panel(&task);

        assert!(html.contains("Changed Files"));
        assert!(html.contains("src/app.ts"));
        assert!(html.contains("+12"));
        assert!(html.contains("-4"));
        assert!(html.contains("fa-code-compare"));
    }

    #[test]
    fn render_task_actions_for_review_includes_review_controls() {
        let mut task = sample_task();
        task.status = TaskStatus::Review;
        task.pr_url = Some("https://example.com/pr/1".to_string());

        let html = render_task_actions(&task);

        assert!(html.contains("hx-post=\"/htmx/tasks/task-1/request-changes\""));
        assert!(html.contains("hx-post=\"/htmx/tasks/task-1/mark-merged\""));
        assert!(html.contains("hx-post=\"/htmx/tasks/task-1/mark-closed\""));
        assert!(html.contains("href=\"https://example.com/pr/1\""));
        assert!(!html.contains(">Create PR<"));
        assert!(html.contains("PR created"));
    }

    #[test]
    fn render_board_shell_uses_overlay_drawer_and_full_width_board() {
        let repo = sample_repo();
        let task = sample_task();

        let html = render_board_shell(&[repo], Some("repo-1"), &[task], None);

        assert!(html.contains("draggingTaskId: null"));
        assert!(html.contains("handleDrop(columnId)"));
        assert!(html.contains("/htmx/tasks/${taskId}/move"));
        assert!(html.contains("fixed inset-y-0 right-0 z-50"));
        assert!(html.contains("w-[640px]"));
        assert!(html.contains("max-w-full overflow-x-auto"));
        assert!(html.contains("flex w-max min-w-full gap-4"));
        assert!(!html.contains("Open first task"));
        assert!(!html.contains("xl:grid-cols-[minmax(0,1fr)_420px]"));
        assert!(html.contains("overflow-hidden"));
        assert!(!html.contains("-mx-4"));
        assert!(!html.contains("md:-mx-6"));
    }

    #[test]
    fn render_board_shell_opens_drawer_when_open_task_is_provided() {
        let repo = sample_repo();
        let task = sample_task();

        let html = render_board_shell(&[repo], Some("repo-1"), std::slice::from_ref(&task), Some(&task));

        assert!(html.contains("drawerOpen: true"));
        assert!(html.contains("Build HTMX board"));
        assert!(html.contains("fa-code-compare"));
    }

    #[test]
    fn render_diff_page_content_uses_diff2html_when_raw_patch_exists() {
        let mut task = sample_task();
        task.changes_data = Some(
            serde_json::json!({
                "files": [
                    {
                        "path": "src/app.ts",
                        "status": "modified",
                        "additions": 12,
                        "deletions": 4,
                        "oldContent": "const app = 'v1';\n",
                        "newContent": "const app = 'v2';\n"
                    },
                    {
                        "path": "README.md",
                        "status": "added",
                        "additions": 8,
                        "deletions": 0,
                        "newContent": "# Agent Board\n"
                    }
                ],
                "diff": "diff --git a/src/app.ts b/src/app.ts\nindex 1111111..2222222 100644\n--- a/src/app.ts\n+++ b/src/app.ts\n@@ -1 +1 @@\n-const app = 'v1';\n+const app = 'v2';\n"
            })
            .to_string(),
        );

        let html = render_diff_page_content(&task);

        assert!(html.contains("+20"));
        assert!(html.contains("-4"));
        assert!(html.contains("2 files"));
        assert!(html.contains("Render mode"));
        assert!(html.contains("diff2htmlController('side-by-side')"));
        assert!(html.contains("id=\"diff2html-root\""));
        assert!(html.contains("id=\"diff2html-source\""));
        assert!(html.contains("diff --git a/src/app.ts b/src/app.ts"));
        assert!(html.contains("h-[780px]"));
        assert!(html.contains("xl:min-h-[780px]"));
    }

    #[test]
    fn render_diff_page_content_falls_back_when_raw_patch_is_missing() {
        let mut task = sample_task();
        task.changes_data = Some(
            serde_json::json!({
                "files": [
                    {
                        "path": "src/app.ts",
                        "status": "modified",
                        "additions": 2,
                        "deletions": 1,
                        "oldContent": "const app = 'v1';\nconst keep = true;\n",
                        "newContent": "const app = 'v2';\nconst keep = true;\nconst added = true;\n"
                    }
                ]
            })
            .to_string(),
        );

        let html = render_diff_page_content(&task);

        assert!(html.contains("Changed Files"));
        assert!(html.contains("Switch to unified"));
        assert!(html.contains("src/app.ts"));
        assert!(!html.contains("id=\"diff2html-root\""));
    }

    #[test]
    fn render_layout_includes_diff2html_controller() {
        let html = render_layout("Diff", "/htmx/board", "<main>content</main>");

        assert!(html.contains("function diff2htmlController("));
        assert!(html.contains("new Diff2HtmlUI("));
        assert!(html.contains("matching: 'lines'"));
        assert!(html.contains("outputFormat: this.outputFormat"));
    }

    #[test]
    fn render_diff_page_content_keeps_raw_patch_details_for_debugging() {
        let mut task = sample_task();
        task.changes_data = Some(
            serde_json::json!({
                "diff": "diff --git a/src/app.ts b/src/app.ts\nindex 1111111..2222222 100644\n--- a/src/app.ts\n+++ b/src/app.ts\n@@ -1,3 +1,4 @@\n const a = 1;\n-const b = 2;\n+const b = 20;\n const c = 3;\n+const d = 4;\n",
                "files": [
                    {
                        "path": "src/app.ts",
                        "status": "modified",
                        "additions": 2,
                        "deletions": 1,
                        "oldContent": "const a = 1;\nconst b = 2;\nconst c = 3;\n",
                        "newContent": "const a = 1;\nconst b = 20;\nconst c = 3;\nconst d = 4;\n"
                    }
                ]
            })
            .to_string(),
        );

        let html = render_diff_page_content(&task);

        assert!(html.contains("Raw patch"));
        assert!(html.contains("@@ -1,3 +1,4 @@"));
    }

    #[test]
    fn render_diff_page_content_shows_deleted_and_added_fallback_messages() {
        let mut task = sample_task();
        task.changes_data = Some(
            serde_json::json!({
                "files": [
                    {
                        "path": "src/removed.rs",
                        "status": "deleted",
                        "additions": 0,
                        "deletions": 9
                    },
                    {
                        "path": "src/new.rs",
                        "status": "added",
                        "additions": 7,
                        "deletions": 0
                    }
                ]
            })
            .to_string(),
        );

        let html = render_diff_page_content(&task);

        assert!(html.contains("File was deleted (content not available)"));
        assert!(html.contains("New file (content not available)"));
    }

    #[test]
    fn render_diff_page_content_handles_empty_changes() {
        let task = sample_task();

        let html = render_diff_page_content(&task);

        assert!(html.contains("No changes found"));
        assert!(html.contains("This task has not made any code changes yet."));
    }

    #[test]
    fn render_layout_includes_extended_task_stream_handlers() {
        let html = render_layout("Board", "/htmx/board", "<main>content</main>");

        assert!(html.contains("connectionStatus: 'disconnected'"));
        assert!(html.contains("timeoutWarning: ''"));
        assert!(html.contains("toolActivities: []"));
        assert!(html.contains("this.eventSource.addEventListener('timeout_warning'"));
        assert!(html.contains("this.eventSource.addEventListener('tool_activity'"));
        assert!(html.contains("this.eventSource.addEventListener('complete'"));
        assert!(html.contains("this.eventSource.addEventListener('error'"));
        assert!(html.contains("reconnect()"));
        assert!(html.contains("async sendChat()"));
        assert!(html.contains("fetch(`/api/tasks/${this.taskId}/feedback`"));
    }

    fn sample_task() -> Task {
        Task {
            id: "task-1".to_string(),
            title: "Build HTMX board".to_string(),
            description: "Implement the board".to_string(),
            repo_url: "file:///tmp/agent-board".to_string(),
            target_branch: "main".to_string(),
            context_files: Vec::new(),
            build_command: None,
            repository_id: Some("repo-1".to_string()),
            user_input: Some("Build HTMX board".to_string()),
            generated_spec: None,
            generated_spec_at: None,
            final_spec: None,
            spec_approved_at: None,
            was_spec_edited: false,
            branch_name: None,
            pr_number: None,
            agent_type: Some("codex".to_string()),
            agent_model: None,
            changes_data: None,
            conflict_files: None,
            base_commit: None,
            status: TaskStatus::Draft,
            pr_url: None,
            error: None,
            created_at: "2026-03-19T00:00:00Z".to_string(),
            updated_at: "2026-03-19T00:00:00Z".to_string(),
        }
    }

    fn sample_provider_options() -> Vec<HtmxProviderOption> {
        vec![
            HtmxProviderOption {
                id: "codex".to_string(),
                name: "Codex".to_string(),
                enabled: true,
                disabled_reason: None,
                models: vec![agent_detection_service::AgentModel {
                    id: "gpt-5.3-codex".to_string(),
                    name: "GPT-5.3 Codex".to_string(),
                    description: None,
                }],
            },
            HtmxProviderOption {
                id: "claude-code".to_string(),
                name: "Claude Code".to_string(),
                enabled: false,
                disabled_reason: Some("Not installed locally".to_string()),
                models: Vec::new(),
            },
            HtmxProviderOption {
                id: "copilot".to_string(),
                name: "GitHub Copilot".to_string(),
                enabled: true,
                disabled_reason: None,
                models: vec![agent_detection_service::AgentModel {
                    id: "gpt-4.1".to_string(),
                    name: "GPT-4.1".to_string(),
                    description: None,
                }],
            },
            HtmxProviderOption {
                id: "openrouter".to_string(),
                name: "OpenRouter".to_string(),
                enabled: false,
                disabled_reason: Some("Connect credentials in Settings".to_string()),
                models: Vec::new(),
            },
        ]
    }

    fn sample_settings_view() -> HtmxSettingsView {
        HtmxSettingsView {
            default_agent_type: Some("codex".to_string()),
            default_agent_model: Some("gpt-5.3-codex".to_string()),
            agent_options: sample_provider_options(),
            openrouter_connected: true,
            openrouter_model: Some("openai/gpt-4.1-mini".to_string()),
            minimax_connected: false,
            minimax_model: None,
            github_connected: false,
            github_username: None,
            github_oauth_configured: false,
            gitlab_connected: true,
            gitlab_username: Some("gitlab-user".to_string()),
        }
    }
}
