use askama::Template;

#[derive(Template)]
#[template(path = "layout/base.html", escape = "none")]
pub struct LayoutTemplate<'a> {
    pub title: &'a str,
    pub nav_html: &'a str,
    pub body_html: &'a str,
    pub inline_style: &'a str,
    pub inline_scripts: &'a str,
}

#[derive(Template)]
#[template(path = "settings/page.html", escape = "none")]
pub struct SettingsPageTemplate<'a> {
    pub notice_markup: &'a str,
    pub selected_agent: &'a str,
    pub selected_model: &'a str,
    pub provider_models_json: &'a str,
    pub agent_options_html: &'a str,
    pub agent_model_inputs_html: &'a str,
    pub openrouter_card_html: &'a str,
    pub minimax_card_html: &'a str,
    pub github_card_html: &'a str,
    pub gitlab_card_html: &'a str,
    pub mcp_url: &'a str,
}

#[derive(Template)]
#[template(path = "mcp/page.html", escape = "none")]
pub struct McpSetupPageTemplate<'a> {
    pub url: &'a str,
    pub port: u16,
    pub tabs_html: &'a str,
    pub panels_html: &'a str,
}
