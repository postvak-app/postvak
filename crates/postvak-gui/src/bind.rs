//! State into the window and the window's callbacks back into `UiAction`s. `present` sets the window's properties and
//! models from `&App`; `connect` hands each callback to `super::on`, which asks the app what it means and applies it.
//! Nothing here changes state.
use slint::language::{SortOrder, StandardListViewItem, TableColumn};
use slint::{ComponentHandle, Model, ModelRc, SharedString};

use postvak_core::config;

use super::compose::{self, ComposeField, Composer};
use super::draft::{self, ACTIONS, Condition, Draft, Field, Op};
use super::folders::{self, Entry, FolderEntry};
use super::html::{self, HtmlState};
use super::keys::{self, Key, Named, Press};
use super::preferences::{self, Section, Setting};
use super::rows::{ListModel, PageModel, model, sync, synced};
use super::rules::SheetSort;
use super::state::{self, App, ComposeTarget, Focus, OpenAtLogin, UiAction, View};
use super::ui::{
    AccountFields, AccountPreferences, ActionData, AttachmentData, BodyInfo, CodeLine, ComposeData,
    ComposePart, ComposeSpot, ComposeState, ComposeWindow, ConditionData, Dialog, Dot, FolderItem,
    FolderKind, ForwardData, ForwardLineData, KeyHelp, MailWindow, MenuAction, MenuChoice,
    MenuState, OutboxEntry, PageInfo, Pane, Preferences, ProposalData, ProvenanceData, Remote,
    RuleData, RuleEditor, RunData, SampleData, SelectedData, Sheet, SignaturePreferences,
    SmtpPreferences, StatusLine, Theme, ThemePreference, ToolButton, WhyLine,
};
use super::{account, body, icons, list, menu, rules, status, toolbar};
use postvak_core::message::clean;
use postvak_core::send::reply::ReplyTo;

/// What a callback asks the app: the actions it means, in order.
pub(crate) type Ask = Box<dyn FnOnce(&App) -> Vec<UiAction>>;

/// An `Ask` for at most one action.
fn one(f: impl FnOnce(&App) -> Option<UiAction> + 'static) -> Ask {
    Box::new(move |app| f(app).into_iter().collect())
}

/// The form's fields as the window sent them.
pub(crate) fn account_fields(fields: AccountFields) -> account::Fields {
    account::Fields {
        name: fields.name.into(),
        host: fields.host.into(),
        port: fields.port.into(),
        username: fields.username.into(),
        password: fields.password.into(),
        address: fields.address.into(),
        starttls: fields.starttls,
        smtp_host: fields.smtp_host.into(),
        smtp_port: fields.smtp_port.into(),
        smtp_starttls: fields.smtp_starttls,
    }
}

/// What never changes while the window is open.
pub(crate) fn init(window: &MailWindow) {
    window.set_list_min_width(list::MIN_WIDTH);
    init_editor(window);
    window.set_close_icon(icons::CLOSE.into());
    window.set_search_icon(icons::SEARCH.into());
    window.set_filter_icon(icons::FILTER.into());
    window.set_choice_icon(icons::CARET_DOWN.into());
    window.set_send_icon(icons::SENT.into());
    window.set_attach_icon(icons::PAPERCLIP.into());
    window.set_inbox_icon(icons::INBOX.into());
    window.set_envelope_icon(icons::MARK_UNREAD.into());
    window.set_rule_icon(icons::RULES.into());
    window.set_check_icon(icons::CHECK.into());
    window.set_verified_icon(icons::VERIFIED.into());
    window.set_unverified_icon(icons::UNVERIFIED.into());
    window.set_more_icon(icons::MORE.into());
    window.set_reply_icon(icons::REPLY.into());
    window.set_file_icon(icons::FILE.into());
    window.set_sync_icon(icons::SYNC.into());
    window.set_save_icon(icons::SAVE.into());
    window.set_source_icon(icons::SOURCE.into());
    window.set_search_hint(toolbar::SEARCH_HINT.into());
    window.set_new_mail_icon(icons::NEW_MAIL.into());
    window.set_new_mail_hint(toolbar::new_mail_hint().into());
    window.set_new_mail_key(toolbar::new_mail_key().into());
    window.set_sync_hint(status::sync_key().into());
    window.set_version(format!("v{}", status::VERSION).into());
    window.set_description(env!("CARGO_PKG_DESCRIPTION").into());
    window.set_license(env!("CARGO_PKG_LICENSE").into());
    window.set_repository(env!("CARGO_PKG_REPOSITORY").into());
    window.set_homepage(env!("CARGO_PKG_HOMEPAGE").into());
    let help = keys::HELP.map(|(keys, what)| KeyHelp {
        keys: keys.into(),
        what: what.into(),
    });
    window.set_keys(model(help));
}

/// Shows `app` in `window`. It runs after every callback and tick, so the models are updated in place.
pub(crate) fn present(app: &App, window: &MailWindow) {
    window
        .global::<Theme>()
        .set_preference(preference(app.theme));
    window.set_config_changed(app.config_changed);
    window.set_focused_pane(pane(app.focus));
    window.set_mail_view(app.view.lists_mail());
    let buttons = toolbar::buttons(app).map(|b| ToolButton {
        icon: b.icon.into(),
        name: b.name.into(),
        hint: b.hint.into(),
        label: b.label.into(),
    });
    let (moving, marks) = buttons.split_at(toolbar::MOVING);
    sync(window.get_tool_buttons(), moving.to_vec(), |m| {
        window.set_tool_buttons(m)
    });
    sync(window.get_mark_buttons(), marks.to_vec(), |m| {
        window.set_mark_buttons(m)
    });
    window.set_tool_buttons_enabled(toolbar::enabled(app));

    let folders = folders::entries(app).iter().map(folder_item).collect();
    sync_folders(window.get_folders(), folders, |m| window.set_folders(m));
    // Rules counts proposals waiting for the user, so its count is a badge rather than an unread count.
    let badge = |(i, mut item): (usize, FolderItem)| {
        item.badge = i == 0;
        item
    };
    let pinned = folders::pinned(app)
        .iter()
        .map(folder_row)
        .enumerate()
        .map(badge)
        .collect();
    sync_folders(window.get_pinned(), pinned, |m| window.set_pinned(m));

    let line = status_line(status::summary(app), &app.accounts);
    if window.get_status_line() != line {
        window.set_status_line(line);
    }
    window.set_status_detail(status::detail(app).into());
    let update = app
        .newer_release()
        .map(status::update_text)
        .unwrap_or_default();
    window.set_update(update.into());

    present_list(app, window);
    present_body(app, window);
    present_composer(app, window);
    present_sheet(app, window);
    present_editor(app, window);
    present_preferences(app, window);

    let enabled = |item: MenuAction| menu::action(item, app).is_some();
    window.set_menu(MenuState {
        save_eml: enabled(MenuAction::SaveEml),
        view_source: enabled(MenuAction::ViewSource),
        search: enabled(MenuAction::Search),
        message: toolbar::enabled(app),
        text_or_html: enabled(MenuAction::TextOrHtml),
        original_colours: enabled(MenuAction::OriginalColours),
        shows_original_colours: app.body.as_ref().is_some_and(|b| b.original_colours),
        mark_folder_read: enabled(MenuAction::MarkFolderRead),
        new_folder: enabled(MenuAction::NewFolder),
        open_at_login: enabled(MenuAction::OpenAtLogin),
        opens_at_login: app.open_at_login.checked(),
    });
    window.set_about_open(app.about_open);
    // The last warning stays for the dialog's fade out.
    window.set_apply_confirm_open(app.apply_confirm.is_some());
    if let Some(confirm) = &app.apply_confirm {
        window.set_apply_confirm(confirm.warning.as_str().into());
    }
    window.set_account_open(app.account_form.is_some());
    // The last form stays for the dialog's fade out; a fresh one would take the keyboard back.
    if let Some(form) = &app.account_form {
        window.set_account_error(form.error.as_deref().unwrap_or_default().into());
        window.set_account_saving(form.saving.is_some());
        window.set_account_progress(account::progress(form.phase).into());
        window.set_account_unsent(form.unsent);
    }

    present_folder_dialog(app, window);
    window.set_help_open(app.help_open);
    window.set_history_open(app.history_open);
    let history = status::history(app)
        .into_iter()
        .map(SharedString::from)
        .collect();
    sync(window.get_history(), history, |m| window.set_history(m));
    window.set_outbox_open(app.outbox_open);
    let outbox = status::outbox_rows(app)
        .into_iter()
        .map(|row| OutboxEntry {
            title: row.title.into(),
            state: row.state.into(),
            failed: row.failed,
            retry: row.retry.is_some(),
        })
        .collect();
    sync(window.get_outbox(), outbox, |m| window.set_outbox(m));
}

fn present_folder_dialog(app: &App, window: &MailWindow) {
    let question = folders::question(app);
    window.set_folder_open(question.is_some());
    let Some(question) = question else { return };
    window.set_folder_title(question.title.into());
    window.set_folder_text(question.text.into());
    window.set_folder_field(question.name.is_some());
    window.set_folder_name(question.name.unwrap_or_default().into());
    window.set_folder_error(question.error.unwrap_or_default().into());
    sync(
        window.get_folder_buttons(),
        choices(&question.buttons),
        |m| window.set_folder_buttons(m),
    );
    sync(window.get_folder_danger(), question.danger, |m| {
        window.set_folder_danger(m)
    });
}

fn present_list(app: &App, window: &MailWindow) {
    window.set_list_title(list::title(&app.view).unwrap_or_default().into());
    window.set_list_banner(list::banner(app).unwrap_or_default().into());
    let toast = app.toast.as_ref();
    window.set_toast(
        toast
            .map(|toast| toast.text.clone())
            .unwrap_or_default()
            .into(),
    );
    window.set_toast_undo(toast.is_some_and(|toast| toast.undo));
    window.set_toast_send_now(toast.is_some_and(|toast| toast.count_down.is_some()));
    window.set_filter_label(list::filter_label(app.filter).unwrap_or_default().into());
    let filter = list::FILTERS.iter().position(|(_, f)| *f == app.filter);
    window.set_list_filter(
        filter
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or_default(),
    );
    window.set_searching(app.search.is_some());
    window.set_search_hint_text(list::search_hint(&app.view).into());
    window.set_results(list::results(app).into());
    let empty = if app.list.rows.is_empty() && app.list.loaded {
        list::empty(&app.view, app.search.as_deref(), app.filter)
    } else {
        String::new()
    };
    window.set_list_empty(empty.into());
    window.set_marked_count(i32::try_from(app.list.marked.len()).unwrap_or(i32::MAX));
    let rows = window.get_rows();
    match rows.as_any().downcast_ref::<ListModel>() {
        Some(model) => model.update(app),
        None => {
            let model = ListModel::default();
            model.update(app);
            window.set_rows(ModelRc::new(model));
        }
    }
    if let Some(row) = app.list.show_row {
        window.set_list_show_row(i32::try_from(row).unwrap_or(i32::MAX));
        window.set_list_show_serial(window.get_list_show_serial().wrapping_add(1));
    }
    window.set_move_open(app.move_picker.is_some());
    let targets = app
        .move_targets()
        .into_iter()
        .map(|name| SharedString::from(clean(name, false)));
    sync(window.get_move_targets(), targets.collect(), |m| {
        window.set_move_targets(m)
    });
}

/// The provenance strip as the window draws it; an empty one when no rule acted on the message.
fn provenance_data(pane: &body::Pane) -> ProvenanceData {
    let Some(p) = &pane.provenance else {
        return ProvenanceData::default();
    };
    let target = if p.target.is_empty() {
        String::new()
    } else {
        format!(" {}", p.target)
    };
    let removed = if p.removed { " (removed)" } else { "" };
    let why = pane
        .why
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|(text, met)| WhyLine {
            text: text.as_str().into(),
            met: *met,
        });
    ProvenanceData {
        shown: true,
        verb: p.verb.as_str().into(),
        target: p.target.as_str().into(),
        rule: p.rule.as_str().into(),
        when: p.when.as_str().into(),
        sentence: format!("{}{target} by rule {} {}{removed}", p.verb, p.rule, p.when).into(),
        removed: p.removed,
        move_back: p
            .move_back
            .as_deref()
            .map(crate::folders::label)
            .unwrap_or_default()
            .into(),
        more: i32::try_from(p.all.len().saturating_sub(1)).unwrap_or(i32::MAX),
        open: pane.provenance_open,
        all: model(
            p.all
                .iter()
                .map(|line| SharedString::from(line.as_str()))
                .collect::<Vec<_>>(),
        ),
        why_open: pane.why.is_some(),
        why: model(why.collect::<Vec<_>>()),
    }
}

/// Styled runs as the window draws them.
fn runs(runs: &[rules::Run]) -> Vec<RunData> {
    (runs.iter())
        .map(|(text, kind)| RunData {
            text: text.as_str().into(),
            kind: *kind,
        })
        .collect()
}

/// A list change's card, with its dry run once counted.
fn list_proposal_data(app: &App, p: &rules::Proposal) -> ProposalData {
    let run = app.rules.list_runs.get(&p.name);
    let (count, label, lines) = run.map(rules::list_run_lines).unwrap_or_default();
    ProposalData {
        list: true,
        counting: run.is_none(),
        count: count.to_string().into(),
        count_label: label.into(),
        samples: model(
            (lines.into_iter())
                .map(|(rule, change)| SampleData {
                    subject: rule.into(),
                    date: change.into(),
                })
                .collect::<Vec<_>>(),
        ),
        rest: "Nothing changes until approved; then the rules act as changed on new mail.".into(),
        error: run
            .and_then(|run| run.error.clone())
            .unwrap_or_default()
            .into(),
        ..card_data(p)
    }
}

/// What every proposal's card shows whether or not its dry run is counted: who, what, and its TOML.
fn card_data(p: &rules::Proposal) -> ProposalData {
    ProposalData {
        label: p.label.as_str().into(),
        by: p.by.as_str().into(),
        summary: p.summary.as_str().into(),
        note: p.note.as_str().into(),
        edits: p.edits,
        list: p.list,
        toml: p.toml.as_str().into(),
        marks: p.marks.as_str().into(),
        sentence: model(runs(&p.sentence)),
        sentence_text: p
            .sentence
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<String>()
            .into(),
        code: model(
            (p.code.iter())
                .map(|(mark, line)| CodeLine {
                    mark: mark.as_str().into(),
                    runs: model(runs(line)),
                })
                .collect::<Vec<_>>(),
        ),
        ..ProposalData::default()
    }
}

/// A proposal's card, with its dry run once counted.
fn proposal_data(app: &App, p: &rules::Proposal) -> ProposalData {
    if p.list {
        return list_proposal_data(app, p);
    }
    let run = app.rules.dry_runs.get(&p.name);
    let rule = app.rules.file.rules.iter().find(|r| r.name == p.name);
    let now = chrono::Local::now();
    let samples = run.map_or_else(Vec::new, |run| {
        (run.samples.iter())
            .map(|(subject, at)| SampleData {
                subject: subject.as_str().into(),
                date: list::list_date(*at, &now).into(),
            })
            .collect()
    });
    ProposalData {
        counting: run.is_none(),
        count: run
            .map_or_else(String::new, |run| run.count.to_string())
            .into(),
        count_label: match (run, rule) {
            (Some(run), Some(rule)) => rules::would_be(rule, run.count),
            _ => String::new(),
        }
        .into(),
        samples: model(samples),
        more: run.map_or_else(String::new, rules::dry_run_more).into(),
        rest: run.map_or_else(String::new, rules::dry_run_rest).into(),
        warnings: run
            .map_or_else(String::new, |run| run.warnings.join("\n"))
            .into(),
        error: run
            .and_then(|run| run.error.clone())
            .unwrap_or_default()
            .into(),
        ..card_data(p)
    }
}

fn present_body(app: &App, window: &MailWindow) {
    let pane = body::pane(app);
    let text = |value: Option<String>| SharedString::from(value.unwrap_or_default());
    let shown = window.get_body_info();
    let strings = |current, items: Vec<String>| {
        synced(current, items.into_iter().map(SharedString::from).collect())
    };
    // Drawn once per logo: the shown image is kept while the record is the same. A logo the window cannot draw shows
    // the initials.
    let logo_key = pane
        .logo
        .as_ref()
        .map(|(key, _)| key.as_str())
        .unwrap_or_default();
    let logo = if shown.logo_key == logo_key {
        shown.has_logo.then(|| shown.logo.clone())
    } else {
        pane.logo
            .as_ref()
            .and_then(|(_, svg)| slint::Image::load_from_svg_data(svg.as_bytes()).ok())
    };
    let provenance = provenance_data(&pane);
    let info = BodyInfo {
        empty: pane.empty.unwrap_or_default().into(),
        empty_hint: pane.hint.unwrap_or_default().into(),
        subject: text(pane.subject),
        initials: pane.initials.into(),
        tint: i32::try_from(pane.tint).unwrap_or_default(),
        has_logo: logo.is_some(),
        logo: logo.unwrap_or_default(),
        logo_key: logo_key.into(),
        name: pane.name.into(),
        address: text(pane.address),
        verified: text(pane.verified),
        unverified: text(pane.unverified),
        short_date: pane.short_date.into(),
        full_date: pane.full_date.into(),
        to: text(pane.to),
        cc: text(pane.cc),
        downloaded: pane.downloaded,
        missing: pane.missing.into(),
        has_html: pane.has_html,
        shows_html: pane.shows_html,
        text_note: pane.text_note.unwrap_or_default().into(),
        adapts: pane.adapts,
        original_colours: pane.original_colours,
        attachments: synced(
            shown.attachments.clone(),
            pane.attachments
                .into_iter()
                .map(|(name, size)| AttachmentData {
                    name: name.into(),
                    size: size.into(),
                })
                .collect(),
        ),
        attachments_pending: pane.attachments_pending,
        saved: text(pane.saved),
        unsubscribe: pane.unsubscribe,
        unsubscribed: pane.unsubscribed,
        reply: pane.reply,
        reply_all: pane.reply_all,
        reply_list: pane.reply_list,
        edit_draft: pane.edit_draft,
        provenance,
        links: strings(shown.links.clone(), pane.links),
    };
    if info != shown {
        window.set_body_info(info);
    }
    let (title, selected) = body::selection(app).unwrap_or_default();
    window.set_selection_title(title.into());
    let selected = selected.into_iter().map(|s| SelectedData {
        who: s.who.into(),
        subject: s.subject.into(),
        date: s.date.into(),
        unread: s.unread,
    });
    sync(window.get_selection(), selected.collect(), |m| {
        window.set_selection(m)
    });
    // Messages can be megabytes: set the text only when it changed.
    let body_text = app
        .body
        .as_ref()
        .and_then(|b| b.text.as_deref())
        .unwrap_or_default();
    if window.get_body_text() != body_text {
        window.set_body_text(body_text.into());
    }
    present_page(app, window);
    let source = app.body.as_ref().and_then(|b| b.source.as_ref());
    window.set_source_open(source.is_some());
    // The last source stays for the dialog's fade out, until another is shown.
    if let Some(source) = source
        && window.get_source_text() != source.text
    {
        window.set_source_text(source.text.as_str().into());
        let rows = source
            .rows
            .iter()
            .map(|r| SharedString::from(&source.text[r.clone()]));
        window.set_source_rows(model(rows));
        // Monospace: a row is as wide as its characters, at about 0.6 em each.
        let widest = source
            .rows
            .iter()
            .map(|r| source.text[r.clone()].chars().count())
            .max();
        // A row is at most SOURCE_ROW characters, so the cast loses nothing.
        window.set_source_widest(widest.unwrap_or(0) as f32 * 8.5);
    }
}

fn compose_data(composer: &Composer) -> ComposeData {
    let (error_at, error) = match &composer.error {
        Some((field, error)) => (compose_spot(*field), error.as_str()),
        None => (ComposeSpot::None, ""),
    };
    ComposeData {
        open: true,
        loading: composer.loading,
        sending: composer.sending,
        saving: composer.saving,
        from: composer.from.as_str().into(),
        from_index: composer
            .choice_index()
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1),
        to: composer.to.as_str().into(),
        cc: composer.cc.as_str().into(),
        bcc: composer.bcc.as_str().into(),
        show_cc_bcc: composer.show_cc_bcc,
        subject: composer.subject.as_str().into(),
        text: composer.text.as_str().into(),
        forward: composer.kind == compose::ComposeKind::Forward,
        as_attachment: composer.forward_as_attachment,
        size: composer.size_line().into(),
        error_at,
        error: error.into(),
        completing: ComposeSpot::None,
        completion_index: 0,
    }
}

/// Where completions for `field` show; only the address fields have them.
fn completing_spot(field: ComposeField) -> ComposeSpot {
    match field {
        ComposeField::Bcc => ComposeSpot::Bcc,
        ComposeField::Cc => ComposeSpot::Cc,
        ComposeField::To => ComposeSpot::To,
        ComposeField::From | ComposeField::Subject | ComposeField::Text => ComposeSpot::None,
    }
}

fn compose_spot(field: compose::Field) -> ComposeSpot {
    match field {
        compose::Field::Attachments => ComposeSpot::Attachments,
        compose::Field::Bcc => ComposeSpot::Bcc,
        compose::Field::Cc => ComposeSpot::Cc,
        compose::Field::From => ComposeSpot::From,
        compose::Field::Note => ComposeSpot::Note,
        compose::Field::Send => ComposeSpot::Send,
        compose::Field::Subject => ComposeSpot::Subject,
        compose::Field::To => ComposeSpot::To,
    }
}

/// Shows `composer` and `question`, with whether Save draft answers it, in a window's `ComposeState`: the mail window, whose reader pane draws the composer,
/// or a new-mail window.
fn show_composer(
    state: &ComposeState,
    composer: Option<&Composer>,
    question: Option<(&str, bool)>,
    completion: Option<&state::Completion>,
) {
    let completion = completion.filter(|c| composer.is_some_and(|composer| composer.id == c.to.id));
    let mut data = composer.map(compose_data).unwrap_or_default();
    if let Some(completion) = completion {
        data.completing = completing_spot(completion.to.field);
        data.completion_index = i32::try_from(completion.chosen).unwrap_or_default();
    }
    if state.get_data() != data {
        state.set_data(data);
    }
    let choices = composer
        .map(|c| {
            c.choice_labels()
                .into_iter()
                .map(SharedString::from)
                .collect()
        })
        .unwrap_or_default();
    sync(state.get_from_choices(), choices, |m| {
        state.set_from_choices(m)
    });
    let files = composer.map(Composer::file_rows).unwrap_or_default();
    let files = files
        .into_iter()
        .map(|(name, size)| AttachmentData {
            name: name.into(),
            size: size.into(),
        })
        .collect();
    sync(state.get_files(), files, |m| state.set_files(m));
    let parts = composer.map(Composer::part_rows).unwrap_or_default();
    let parts = parts
        .into_iter()
        .map(|(name, size, kept)| ComposePart {
            name: name.into(),
            size: size.into(),
            kept,
        })
        .collect();
    sync(state.get_parts(), parts, |m| state.set_parts(m));
    let completions = completion
        .map(|c| c.choices.iter().map(SharedString::from).collect())
        .unwrap_or_default();
    sync(state.get_completions(), completions, |m| {
        state.set_completions(m)
    });
    // The last question stays for the dialog's fade out.
    state.set_leave_open(question.is_some());
    if let Some((question, can_save)) = question {
        state.set_leave_question(question.into());
        state.set_leave_can_save(can_save);
    }
}

/// Turns the callbacks in a window's `ComposeState` into actions on the composer at `target`; see `show_composer`.
fn connect_composer(state: &ComposeState, target: ComposeTarget, on: fn(Ask) -> bool) {
    let act = move |action: UiAction| on(Box::new(move |_| vec![action]));
    state.set_send_hint(compose::send_hint().into());
    state.set_save_hint(compose::save_hint().into());
    state.on_edited(move |field, text| {
        act(UiAction::ComposeEdit(
            target,
            compose_field(field),
            text.into(),
        ));
    });
    state.on_from_chosen(move |i| {
        on(one(move |app| {
            let choice = nth(&app.composer_ref(target)?.from_choices, i)?;
            Some(UiAction::ComposeEdit(
                target,
                ComposeField::From,
                choice.clone(),
            ))
        }));
    });
    state.on_completion_step(move |by| {
        act(UiAction::ComposeCompletionStep(target, by as isize));
    });
    state.on_completion_pick(move |i| {
        if let Ok(i) = usize::try_from(i) {
            act(UiAction::ComposeCompletionPick(target, i));
        }
    });
    state.on_completion_close(move || {
        act(UiAction::ComposeCompletionClose(target));
    });
    state.on_show_cc_bcc(move || {
        act(UiAction::ComposeShowCcBcc(target));
    });
    state.on_attach(move || {
        act(UiAction::ComposeAttach(target));
    });
    state.on_remove_file(move |i| {
        if let Ok(i) = usize::try_from(i) {
            act(UiAction::ComposeRemoveFile(target, i));
        }
    });
    state.on_toggle_part(move |i| {
        if let Ok(i) = usize::try_from(i) {
            act(UiAction::ComposeToggleForwardPart(target, i));
        }
    });
    state.on_as_attachment(move |on| {
        act(UiAction::ComposeForwardAsAttachment(target, on));
    });
    state.on_send(move || {
        act(UiAction::ComposeSend(target));
    });
    state.on_save_draft(move || {
        act(UiAction::ComposeSaveDraft(target));
    });
    state.on_close(move || {
        act(UiAction::ComposeClose(target));
    });
    state.on_discard(move || {
        act(UiAction::ComposeDiscard(target));
    });
    state.on_leave_discard(move || {
        act(UiAction::LeaveComposeDiscard(target));
    });
    state.on_leave_cancel(move || {
        act(UiAction::LeaveComposeCancel(target));
    });
    state.on_leave_save(move || {
        act(UiAction::LeaveComposeSave(target));
    });
}

/// The reader pane's composer, and "Discard this message?" while it asks.
fn present_composer(app: &App, window: &MailWindow) {
    show_composer(
        &window.global::<ComposeState>(),
        app.composer.as_ref(),
        app.leave_question(ComposeTarget::Pane),
        app.completion
            .as_ref()
            .filter(|c| c.to.target == ComposeTarget::Pane),
    );
}

/// New-mail window `id`'s composer, and its "Discard this message?" while it asks.
pub(crate) fn present_new_mail(app: &App, id: u64, window: &ComposeWindow) {
    let composer = app.composer_ref(ComposeTarget::Window(id));
    let question = app.leave_question(ComposeTarget::Window(id));
    let completion = (app.completion.as_ref()).filter(|c| c.to.target == ComposeTarget::Window(id));
    show_composer(
        &window.global::<ComposeState>(),
        composer,
        question,
        completion,
    );
}

/// Wires new-mail window `id`; its close button closes the composer, asking first when it was changed, and Ctrl+N
/// (Cmd+N) opens another.
pub(crate) fn connect_new_mail(window: &ComposeWindow, id: u64, on: fn(Ask) -> bool) {
    window.set_close_icon(icons::CLOSE.into());
    window.set_choice_icon(icons::CARET_DOWN.into());
    window.set_send_icon(icons::SENT.into());
    window.set_attach_icon(icons::PAPERCLIP.into());
    connect_composer(
        &window.global::<ComposeState>(),
        ComposeTarget::Window(id),
        on,
    );
    window.on_new_mail(move || {
        on(Box::new(|_| vec![UiAction::NewMail(None)]));
    });
    window.window().on_close_requested(move || {
        on(Box::new(move |_| {
            vec![UiAction::ComposeClose(ComposeTarget::Window(id))]
        }));
        slint::CloseRequestResponse::KeepWindowShown
    });
}

fn compose_field(field: super::ui::ComposeField) -> ComposeField {
    use super::ui::ComposeField as Shown;
    match field {
        Shown::Bcc => ComposeField::Bcc,
        Shown::Cc => ComposeField::Cc,
        Shown::From => ComposeField::From,
        Shown::Subject => ComposeField::Subject,
        Shown::Text => ComposeField::Text,
        Shown::To => ComposeField::To,
    }
}

fn present_page(app: &App, window: &MailWindow) {
    let waiting = app
        .body
        .as_ref()
        .filter(|b| b.shows_html())
        .and_then(|b| b.html_view.as_ref());
    // Nothing of the page, not even its notes, until it can show whole.
    let view = waiting.filter(|v| v.shown);
    let remote = match view {
        Some(v) if !v.fetching.is_empty() => Remote::Loading,
        Some(v) if !v.remote.is_empty() => Remote::NotLoaded,
        _ => Remote::None,
    };
    let (width, height) = view.and_then(|v| v.page).unwrap_or_default();
    let link = view
        .and_then(|v| v.hover.as_deref())
        .map(|href| clean(href, false));
    window.set_page(PageInfo {
        ready: view.is_some(),
        rendering: waiting.is_some_and(|v| !v.shown && v.slow),
        dark: view.is_some_and(|v| v.dark),
        width,
        height,
        remote,
        remembered: view
            .and_then(|_| app.remembered_sender())
            .unwrap_or_default()
            .into(),
        link: link.unwrap_or_default().into(),
    });
    let selection = view
        .and_then(|v| v.selection.as_deref())
        .unwrap_or_default();
    window.set_page_selection(selection.into());
    let strips = window.get_strips();
    match strips.as_any().downcast_ref::<PageModel>() {
        Some(model) => model.update(view),
        None => {
            let model = PageModel::default();
            model.update(view);
            window.set_strips(ModelRc::new(model));
        }
    }
}

/// The accounts the editor offers: every account, then each by name, then the draft's own when no longer listed.
fn draft_accounts(app: &App) -> Vec<String> {
    let mut names: Vec<String> = app.accounts.iter().map(|a| a.name.clone()).collect();
    if let Some(own) = app.rule_draft.as_ref().and_then(|d| d.account.as_ref())
        && !names.contains(own)
    {
        names.push(own.clone());
    }
    names
}

/// Whether the open rule can run on existing mail: saved as it is, and on.
fn draft_applies(app: &App) -> bool {
    app.rule_draft
        .as_ref()
        .is_some_and(|d| d.original.is_some() && d.enabled && !app.draft_edited())
}

/// The approved lists a condition on `field` may name, sorted: text lists for a text field, domain lists for a domain
/// field.
fn lists_for(app: &App, field: Field) -> Vec<&str> {
    use postvak_core::rules::NamedList;
    (app.rules.file.lists.iter())
        .filter(|(_, list)| match list {
            NamedList::Domains(_) => field.is_domain(),
            NamedList::Text(_) => field.is_text(),
        })
        .map(|(name, _)| name.as_str())
        .collect()
}

/// The addresses a forward may send from: the rule's account's own, then its aliases without a wildcard, then the
/// draft's own when neither lists it. Empty for a rule for every account.
fn from_choices(app: &App, draft: &draft::Draft) -> Vec<String> {
    let Some(account) = draft.account.as_deref() else {
        return Vec::new();
    };
    let mut choices: Vec<String> = (app.accounts.iter())
        .find(|a| a.name == account)
        .and_then(|a| a.identity.as_ref())
        .map(|id| {
            std::iter::once(id.address().to_string())
                .chain(
                    id.alias_patterns()
                        .iter()
                        .filter(|p| !p.contains('*'))
                        .cloned(),
                )
                .collect()
        })
        .unwrap_or_default();
    if let Some(own) = draft.forward.as_ref().and_then(|f| f.from.clone())
        && !choices.iter().any(|c| c.eq_ignore_ascii_case(&own))
    {
        choices.push(own);
    }
    choices
}

fn forward_data(
    app: &App,
    draft: &draft::Draft,
    forward: &draft::ForwardDraft,
    old: &ForwardData,
) -> ForwardData {
    let choices = from_choices(app, draft);
    let from = (forward.from.as_ref())
        .and_then(|own| choices.iter().position(|c| c.eq_ignore_ascii_case(own)))
        .map_or(0, |i| i + 1);
    let mut words = vec![SharedString::from(if draft.account.is_some() {
        "the address of yours it was sent to"
    } else {
        "each account's own address"
    })];
    words.extend(choices.iter().map(|c| SharedString::from(clean(c, false))));
    let text = |value: &str| SharedString::from(clean(value, false));
    ForwardData {
        to: text(&forward.to),
        cc: text(&forward.cc),
        bcc: text(&forward.bcc),
        prefix: text(&forward.subject_prefix),
        note: text(&forward.note),
        attachment_type: text(&forward.attachment_type),
        attachment_name: text(&forward.attachment_name),
        attachment_max: text(&forward.attachment_max),
        max_size: text(&forward.max_size),
        rate: text(&forward.rate),
        from: i32::try_from(from).unwrap_or(0),
        from_choices: synced(old.from_choices.clone(), words),
        from_fixed: draft.account.is_none(),
        as_attachment: forward.as_attachment,
        attachments: match forward.attachments {
            draft::TakeAttachments::All => 0,
            draft::TakeAttachments::None => 1,
            draft::TakeAttachments::Matching => 2,
        },
        strip: forward.strip,
        kept_name: forward
            .kept_name
            .as_ref()
            .map(|name| text(&draft::text_label("name", name)))
            .unwrap_or_default(),
    }
}

/// The editor's fixed choices, which never change while the window is open.
fn init_editor(window: &MailWindow) {
    let editor = window.global::<RuleEditor>();
    let labels = |items: Vec<&str>| model(items.into_iter().map(SharedString::from));
    editor.set_fields(labels(Field::ALL.map(Field::label).to_vec()));
    editor.set_ops(labels(Op::ALL.map(Op::label).to_vec()));
    let domain = Field::FromDomain;
    editor.set_domain_ops(labels(
        domain.ops().iter().map(|op| op.label_on(domain)).collect(),
    ));
    let mut choices: Vec<&str> = ACTIONS.iter().map(draft::action_name).collect();
    choices.push(draft::FORWARD_CHOICE);
    editor.set_action_choices(labels(choices));
}

fn present_editor(app: &App, window: &MailWindow) {
    let editor = window.global::<RuleEditor>();
    // The prompt can show over the reader, when its Rule button would replace an edited rule.
    editor.set_unsaved(app.leave_draft.is_some());
    let draft = app.rule_draft.as_ref().filter(|_| app.view == View::Rules);
    let Some(draft) = draft else {
        editor.set_open(false);
        return;
    };
    let accounts = draft_accounts(app);
    let account = draft
        .account
        .as_ref()
        .and_then(|own| accounts.iter().position(|name| name == own))
        .map_or(0, |i| i + 1);
    let mut choices = vec!["Every account".to_string()];
    choices.extend(accounts.iter().map(|name| clean(name, false)));
    let conditions: Vec<ConditionData> = draft
        .conditions
        .iter()
        .map(|c| {
            let listed = c.op == Op::List;
            ConditionData {
                field: index_of(&Field::ALL, &c.field),
                header: clean(&c.header, false).into(),
                op: index_of(c.field.ops(), &c.op),
                value: clean(&c.value, false).into(),
                text: c.field.is_text(),
                flag: c.field.is_flag(),
                named: c.field == Field::Header,
                domain: c.field.is_domain(),
                listed,
                list_index: position_of(&lists_for(app, c.field), &c.value.as_str()).unwrap_or(-1),
                list_values: (app.rules.file.lists.get(&c.value))
                    .filter(|_| listed)
                    .map(|list| clean(&list.words(), false))
                    .unwrap_or_default()
                    .into(),
            }
        })
        .collect();
    // Each kind's lists once for every row, kept in place so an open choice survives a redraw.
    let names = |field: Field| -> Vec<SharedString> {
        lists_for(app, field)
            .into_iter()
            .map(|name| clean(name, false).into())
            .collect()
    };
    sync(editor.get_text_lists(), names(Field::Subject), |m| {
        editor.set_text_lists(m)
    });
    sync(editor.get_domain_lists(), names(Field::FromDomain), |m| {
        editor.set_domain_lists(m)
    });
    let actions: Vec<ActionData> = draft
        .actions
        .iter()
        .map(|action| {
            let value = match action {
                postvak_core::rules::Action::After(v)
                | postvak_core::rules::Action::Move(v)
                | postvak_core::rules::Action::Tag(v) => Some(v),
                _ => None,
            };
            ActionData {
                name: draft::action_name(action).into(),
                label: clean(&draft::action_label(action), false).into(),
                value: value.map(|v| clean(v, false)).unwrap_or_default().into(),
                takes_value: value.is_some(),
                note: if *action == postvak_core::rules::Action::Delete {
                    "keeps a .eml backup".into()
                } else {
                    SharedString::new()
                },
            }
        })
        .collect();
    let kept: Vec<SharedString> = draft::match_labels(&draft.kept)
        .iter()
        .map(|label| clean(label, false).into())
        .collect();
    editor.set_open(true);
    editor.set_name(clean(&draft.name, false).into());
    editor.set_enabled(draft.enabled);
    editor.set_account(i32::try_from(account).unwrap_or(0));
    let choices = choices.into_iter().map(SharedString::from).collect();
    sync(editor.get_accounts(), choices, |m| editor.set_accounts(m));
    editor.set_folder(clean(draft.folder.as_deref().unwrap_or_default(), false).into());
    sync(editor.get_kept(), kept, |m| editor.set_kept(m));
    sync(editor.get_conditions(), conditions, |m| {
        editor.set_conditions(m)
    });
    sync(editor.get_actions(), actions, |m| editor.set_actions(m));
    editor.set_forwards(draft.forward.is_some());
    if let Some(forward) = &draft.forward {
        editor.set_forward(forward_data(app, draft, forward, &editor.get_forward()));
    }
    editor.set_renaming(draft.renames());
    editor.set_error(draft.error.as_deref().unwrap_or_default().into());
    editor.set_tested(draft.tested.as_deref().unwrap_or_default().into());
    editor.set_confirm_remove(draft.confirm_remove);
    editor.set_applies(draft_applies(app));
    editor.set_saved(draft.original.is_some());
}

const THEMES: [config::Theme; 3] = [
    config::Theme::System,
    config::Theme::Light,
    config::Theme::Dark,
];
const HTML_COLOURS: [config::HtmlColours; 2] =
    [config::HtmlColours::Adapt, config::HtmlColours::Original];

fn present_preferences(app: &App, window: &MailWindow) {
    let shown = window.global::<Preferences>();
    let Some(prefs) = &app.preferences else {
        shown.set_open(false);
        return;
    };
    shown.set_open(true);
    shown.set_section(match prefs.section {
        Section::General => 0,
        Section::Accounts => 1,
        Section::Sending => 2,
    });
    shown.set_theme(index_of(&THEMES, &app.theme));
    shown.set_opens_at_login(app.open_at_login.checked());
    shown.set_open_at_login_enabled(matches!(app.open_at_login, OpenAtLogin::Known(_)));
    let ui = &prefs.config.ui;
    shown.set_check_updates(ui.check_updates);
    shown.set_sender_images(ui.sender_images);
    shown.set_html_colours(index_of(&HTML_COLOURS, &ui.html_colours));
    let names = prefs
        .config
        .accounts
        .iter()
        .map(|a| clean(&a.name, false).into())
        .collect();
    sync(shown.get_accounts(), names, |m| shown.set_accounts(m));
    shown.set_account(i32::try_from(prefs.account).unwrap_or(0));
    if let Some(account) = prefs.config.accounts.get(prefs.account) {
        let old = shown.get_current();
        let words = |items: &[String]| items.iter().map(|i| clean(i, false).into()).collect();
        let labels = |choices: &[(u64, String)]| choices.iter().map(|(_, w)| w.into()).collect();
        let place = |choices: &[(u64, String)], value: u64| {
            index_of(&choices.iter().map(|(v, _)| *v).collect::<Vec<_>>(), &value)
        };
        let sync_choices = preferences::sync_choices(account.sync_interval_secs);
        let keep_choices = preferences::keep_choices(account.trash_retention_days);
        shown.set_current(AccountPreferences {
            address: clean(account.address(), false).into(),
            server: clean(&format!("{}:{}", account.host, account.port), false).into(),
            notify: account.notify,
            index_bodies: account.index_bodies,
            sync: place(&sync_choices, account.sync_interval_secs),
            sync_choices: synced(old.sync_choices, labels(&sync_choices)),
            keep: place(&keep_choices, account.trash_retention_days),
            keep_choices: synced(old.keep_choices, labels(&keep_choices)),
            aliases: synced(
                old.aliases,
                account
                    .aliases
                    .iter()
                    .map(|a| clean(a.pattern(), false).into())
                    .collect(),
            ),
            authserv_ids: synced(
                old.authserv_ids,
                words(account.trusted_authserv_ids.as_deref().unwrap_or_default()),
            ),
        });
    }
    present_sending(app, prefs, &shown);
    shown.set_error(prefs.error.as_deref().unwrap_or_default().into());
}

fn present_sending(app: &App, prefs: &state::PreferencesState, shown: &Preferences) {
    let undo_choices = preferences::undo_choices();
    let labels = undo_choices.iter().map(|(_, w)| w.into()).collect();
    sync(shown.get_undo_choices(), labels, |m| {
        shown.set_undo_choices(m)
    });
    let undo_secs: Vec<u64> = undo_choices.iter().map(|(secs, _)| *secs).collect();
    shown.set_undo(index_of(&undo_secs, &prefs.config.sending.undo_secs));
    let signatures = preferences::signature_rows(&prefs.config)
        .into_iter()
        .map(|s| SignaturePreferences {
            address: clean(&s.address, false).into(),
            text: s.text.into(),
            on_replies: s.on_replies,
        })
        .collect();
    sync(shown.get_signatures(), signatures, |m| {
        shown.set_signatures(m)
    });
    let servers = prefs
        .config
        .accounts
        .iter()
        .map(|account| {
            let (line, can_save_guess) =
                preferences::smtp_line(account, prefs.smtp.get(&account.name));
            let error = match &prefs.smtp_error {
                Some((name, why)) if *name == account.name => why.as_str(),
                _ => "",
            };
            SmtpPreferences {
                address: clean(account.address(), false).into(),
                error: error.into(),
                server: clean(&line, false).into(),
                can_save_guess,
            }
        })
        .collect();
    sync(shown.get_smtp(), servers, |m| shown.set_smtp(m));
    shown.set_smtp_busy(app.setting_smtp.is_some());
}

/// An `Ask` for a change to the account Preferences shows.
fn account_setting(
    setting: impl FnOnce(&config::AccountConfig) -> Option<Setting> + 'static,
) -> Ask {
    one(move |app| {
        let prefs = app.preferences.as_ref()?;
        setting(prefs.config.accounts.get(prefs.account)?).map(UiAction::SetPreference)
    })
}

fn connect_preferences(window: &MailWindow, on: fn(Ask) -> bool) {
    let prefs = window.global::<Preferences>();
    let act = move |action: Option<UiAction>| on(Box::new(move |_| action.into_iter().collect()));
    let set = move |setting: Setting| act(Some(UiAction::SetPreference(setting)));
    prefs.on_section_chosen(move |i| {
        let section = match i {
            1 => Section::Accounts,
            2 => Section::Sending,
            _ => Section::General,
        };
        act(Some(UiAction::PreferencesSection(section)));
    });
    prefs.on_theme_chosen(move |i| {
        act(nth(THEMES, i).map(UiAction::SetTheme));
    });
    prefs.on_open_at_login_toggled(move |on| {
        act(Some(UiAction::SetOpenAtLogin(on)));
    });
    prefs.on_check_updates_toggled(move |on| {
        set(Setting::CheckUpdates(on));
    });
    prefs.on_sender_images_toggled(move |on| {
        set(Setting::SenderImages(on));
    });
    prefs.on_html_colours_chosen(move |i| {
        act(nth(HTML_COLOURS, i).map(|c| UiAction::SetPreference(Setting::HtmlColours(c))));
    });
    prefs.on_account_chosen(move |i| {
        act(usize::try_from(i).ok().map(UiAction::PreferencesAccount));
    });
    prefs.on_notify_toggled(move |checked| {
        on(account_setting(move |a| {
            Some(Setting::Notify(a.name.clone(), checked))
        }));
    });
    prefs.on_index_bodies_toggled(move |checked| {
        on(account_setting(move |a| {
            Some(Setting::IndexBodies(a.name.clone(), checked))
        }));
    });
    prefs.on_sync_chosen(move |i| {
        on(account_setting(move |a| {
            let (secs, _) = nth(preferences::sync_choices(a.sync_interval_secs), i)?;
            Some(Setting::SyncEvery(a.name.clone(), secs))
        }));
    });
    prefs.on_keep_chosen(move |i| {
        on(account_setting(move |a| {
            let (days, _) = nth(preferences::keep_choices(a.trash_retention_days), i)?;
            Some(Setting::KeepDeleted(a.name.clone(), days))
        }));
    });
    prefs.on_add_alias(move |text| {
        let alias = text.to_string();
        on(account_setting(move |a| {
            Some(Setting::AddAlias(a.name.clone(), alias))
        }));
    });
    prefs.on_remove_alias(move |i| {
        on(account_setting(move |a| {
            Some(Setting::RemoveAlias(
                a.name.clone(),
                usize::try_from(i).ok()?,
            ))
        }));
    });
    prefs.on_undo_chosen(move |i| {
        act(nth(preferences::undo_choices(), i)
            .map(|(secs, _)| UiAction::SetPreference(Setting::UndoSecs(secs))));
    });
    prefs.on_save_signature(move |i, text, on_replies| {
        let text = text.to_string();
        on(one(move |app| {
            let prefs = app.preferences.as_ref()?;
            let row = nth(preferences::signature_rows(&prefs.config), i)?;
            Some(UiAction::SetPreference(Setting::Signature {
                address: row.address,
                text,
                on_replies,
            }))
        }));
    });
    let account_name = |i: i32, action: fn(String) -> UiAction| {
        one(move |app| {
            let prefs = app.preferences.as_ref()?;
            let account = prefs.config.accounts.get(usize::try_from(i).ok()?)?;
            Some(action(account.name.clone()))
        })
    };
    prefs.on_save_guess(move |i| {
        on(account_name(i, UiAction::SmtpSaveGuess));
    });
    prefs.on_guess_again(move |i| {
        on(account_name(i, UiAction::SmtpGuessAgain));
    });
    prefs.on_remove_authserv_id(move |i| {
        on(account_setting(move |a| {
            Some(Setting::RemoveAuthservId(
                a.name.clone(),
                usize::try_from(i).ok()?,
            ))
        }));
    });
}

fn index_of<T: PartialEq>(all: &[T], item: &T) -> i32 {
    position_of(all, item).unwrap_or(0)
}

/// Where `item` is in `all`, as the window counts rows; None when it is not there.
fn position_of<T: PartialEq>(all: &[T], item: &T) -> Option<i32> {
    all.iter()
        .position(|x| x == item)
        .and_then(|i| i32::try_from(i).ok())
}

/// An `Ask` that changes a copy of the open rule and hands it back when it differs.
fn edit_draft(change: impl FnOnce(&App, &mut Draft) + 'static) -> Ask {
    one(move |app| {
        let mut draft = app.rule_draft.clone()?;
        change(app, &mut draft);
        (Some(&draft) != app.rule_draft.as_ref()).then(|| UiAction::EditDraft(Box::new(draft)))
    })
}

/// Removes the `index`th of `items`, as the window's callbacks number them, when there is one.
fn remove_nth<T>(items: &mut Vec<T>, index: i32) {
    if let Ok(index) = usize::try_from(index)
        && index < items.len()
    {
        items.remove(index);
    }
}

/// The open rule's row `index`, when there is one.
fn condition(draft: &mut Draft, index: i32) -> Option<&mut Condition> {
    draft.conditions.get_mut(usize::try_from(index).ok()?)
}

fn connect_editor(window: &MailWindow, on: fn(Ask) -> bool) {
    let editor = window.global::<RuleEditor>();
    let act = move |action: UiAction| on(Box::new(move |_| vec![action]));
    editor.on_name_edited(move |text| {
        on(edit_draft(move |_, d| d.name = text.into()));
    });
    editor.on_enabled_toggled(move |enabled| {
        on(edit_draft(move |_, d| d.enabled = enabled));
    });
    editor.on_account_chosen(move |i| {
        on(edit_draft(move |app, d| {
            d.account = usize::try_from(i - 1)
                .ok()
                .and_then(|i| draft_accounts(app).into_iter().nth(i));
        }));
    });
    editor.on_folder_edited(move |text| {
        on(edit_draft(move |_, d| {
            d.folder = (!text.trim().is_empty()).then(|| text.into());
        }));
    });
    editor.on_field_chosen(move |row, i| {
        on(edit_draft(move |_, d| {
            if let (Some(field), Some(c)) = (nth(Field::ALL, i), condition(d, row)) {
                *c = c.with_field(field);
            }
        }));
    });
    editor.on_op_chosen(move |row, i| {
        on(edit_draft(move |_, d| {
            let Some(c) = condition(d, row) else { return };
            if let Some(&op) = nth(c.field.ops(), i) {
                if (op == Op::List) != (c.op == Op::List) {
                    c.value.clear();
                }
                c.op = op;
            }
        }));
    });
    editor.on_list_chosen(move |row, i| {
        on(edit_draft(move |app, d| {
            let Some(c) = condition(d, row) else { return };
            if let Some(name) = nth(lists_for(app, c.field), i) {
                c.value = name.to_string();
            }
        }));
    });
    editor.on_header_edited(move |row, text| {
        on(edit_draft(move |_, d| {
            if let Some(c) = condition(d, row) {
                c.header = text.into();
            }
        }));
    });
    editor.on_value_edited(move |row, text| {
        on(edit_draft(move |_, d| {
            if let Some(c) = condition(d, row) {
                c.value = text.into();
            }
        }));
    });
    editor.on_add_condition(move || {
        on(edit_draft(|_, d| {
            let unused = Field::ALL
                .into_iter()
                .find(|f| d.conditions.iter().all(|c| c.field != *f));
            d.conditions
                .push(Condition::new(unused.unwrap_or(Field::From)));
        }));
    });
    editor.on_remove_condition(move |row| {
        on(edit_draft(move |_, d| remove_nth(&mut d.conditions, row)));
    });
    editor.on_action_chosen(move |i| {
        on(edit_draft(move |_, d| match nth(ACTIONS, i) {
            Some(action) => d.actions.push(action),
            None => _ = d.forward.get_or_insert_default(),
        }));
    });
    editor.on_forward_text(move |field, text| {
        on(edit_draft(move |_, d| {
            if let Some(forward) = &mut d.forward {
                forward.set_text(field, text.as_str());
            }
        }));
    });
    editor.on_forward_choice(move |field, index| {
        on(edit_draft(move |app, d| {
            let choices = from_choices(app, d);
            if let Some(forward) = &mut d.forward {
                forward.choose(field, index, &choices);
            }
        }));
    });
    editor.on_remove_forward(move || {
        on(edit_draft(|_, d| d.forward = None));
    });
    editor.on_action_value_edited(move |i, text| {
        on(edit_draft(move |_, d| {
            let action = usize::try_from(i).ok().and_then(|i| d.actions.get_mut(i));
            if let Some(
                postvak_core::rules::Action::After(value)
                | postvak_core::rules::Action::Move(value)
                | postvak_core::rules::Action::Tag(value),
            ) = action
            {
                *value = text.into();
            }
        }));
    });
    editor.on_remove_action(move |i| {
        on(edit_draft(move |_, d| remove_nth(&mut d.actions, i)));
    });
    editor.on_cancel_remove(move || {
        on(edit_draft(|_, d| d.confirm_remove = false));
    });
    editor.on_save(move || {
        act(UiAction::SaveDraft);
    });
    editor.on_test(move || {
        act(UiAction::TestDraft);
    });
    editor.on_apply(move || {
        on(one(|app| {
            let name = app.rule_draft.as_ref()?.original.clone()?;
            draft_applies(app).then_some(UiAction::ApplyRule(name))
        }));
    });
    editor.on_remove(move |confirmed| {
        act(UiAction::RemoveRule { confirmed });
    });
    editor.on_unsaved_save(move || {
        act(UiAction::UnsavedSave);
    });
    editor.on_unsaved_discard(move || {
        act(UiAction::UnsavedDiscard);
    });
    editor.on_unsaved_cancel(move || {
        act(UiAction::UnsavedCancel);
    });
}

fn present_sheet(app: &App, window: &MailWindow) {
    match app.view {
        View::Rules => {
            window.set_sheet(Sheet::Rules);
            window.set_rules_banner(rules::banner(&app.rules).unwrap_or_default().into());
            let offers: Vec<SharedString> = app
                .rules
                .offers
                .iter()
                .map(|(account, id)| rules::offer_label(account, id).into())
                .collect();
            sync(window.get_rules_offers(), offers, |m| {
                window.set_rules_offers(m)
            });
            let forwards: Vec<ForwardLineData> = (app.rules.forwards.iter())
                .map(|line| ForwardLineData {
                    text: line.text.as_str().into(),
                    approve: line.approve,
                })
                .collect();
            sync(window.get_rules_forwards(), forwards, |m| {
                window.set_rules_forwards(m)
            });
            let filter = app.rules_filter.as_str();
            let proposals: Vec<ProposalData> = rules::shown_proposals(&app.rules.proposals, filter)
                .into_iter()
                .map(|i| &app.rules.proposals[i])
                .map(|p| proposal_data(app, p))
                .collect();
            let busiest = (app.rules.lines.iter())
                .map(|r| r.hits.last_30d)
                .max()
                .unwrap_or(0);
            let lines: Vec<RuleData> = rules::shown_rules(&app.rules.lines, app.sheet_sort, filter)
                .into_iter()
                .map(|i| (i, &app.rules.lines[i]))
                .map(|(i, r)| RuleData {
                    number: (i + 1).to_string().into(),
                    label: r.label.as_str().into(),
                    enabled: r.enabled,
                    account: r.account.as_str().into(),
                    folder: r.folder.as_str().into(),
                    by: r.by.as_str().into(),
                    conditions: r.conditions.as_str().into(),
                    actions: r.actions.as_str().into(),
                    hits: rules::hit_cells(&r.hits).0.into(),
                    fired: rules::hit_cells(&r.hits).1.into(),
                    // The square root, so a quiet rule's bar still shows beside a busy one's.
                    bar: (r.hits.last_30d as f32 / busiest.max(1) as f32).sqrt(),
                    watches: r.watches.as_str().into(),
                    deletes: r.deletes,
                    selected: app
                        .rule_draft
                        .as_ref()
                        .is_some_and(|d| d.original.as_ref() == Some(&r.name)),
                })
                .collect();
            window.set_rules_counts(
                rules::counts(app.rules.lines.len(), app.rules.proposals.len()).into(),
            );
            window.set_rules_empty(rules::no_rules(filter).into());
            let sort = app.sheet_sort;
            window.set_rules_sort(
                sort.and_then(|s| i32::try_from(s.column).ok())
                    .unwrap_or(-1),
            );
            window.set_rules_ascending(sort.is_none_or(|s| s.ascending));
            window.set_rules_reorderable(rules::reorderable(sort));
            sync(window.get_proposals(), proposals, |m| {
                window.set_proposals(m)
            });
            sync(window.get_rules(), lines, |m| window.set_rules(m));
        }
        View::Activity => {
            window.set_sheet(Sheet::Activity);
            let rows = rules::activity_cells(app);
            present_table(window, &rules::ACTIVITY_COLUMNS, &rows, app.sheet_sort);
            window.set_sheet_empty(rules::NO_ACTIVITY.into());
            let undoable = rules::activity_undoable(app);
            let shown = rules::sheet_order(&rows, app.sheet_sort)
                .into_iter()
                .map(|i| undoable.get(i).copied().unwrap_or_default())
                .collect();
            sync(window.get_sheet_undoable(), shown, |m| {
                window.set_sheet_undoable(m)
            });
        }
        View::Trash => {
            window.set_sheet(Sheet::Backups);
            let rows = rules::trash_cells(app);
            present_table(window, &rules::TRASH_COLUMNS, &rows, app.sheet_sort);
            window.set_sheet_empty(rules::NO_TRASH.into());
            window.set_purge_hint(rules::purge_hint(app).into());
        }
        View::AllInboxes | View::Folder { .. } => {}
    }
}

/// Puts a table's columns and rows, in `sort`'s order, into the window. Unchanged rows keep the chosen row, and
/// unchanged sorting keeps the widths the user dragged the columns to.
fn present_table<const N: usize>(
    window: &MailWindow,
    columns: &[rules::Column; N],
    rows: &[[String; N]],
    sort: Option<SheetSort>,
) {
    let sort_order = |column: usize| match sort {
        Some(SheetSort {
            column: c,
            ascending,
        }) if c == column => {
            if ascending {
                SortOrder::Ascending
            } else {
                SortOrder::Descending
            }
        }
        _ => SortOrder::Unsorted,
    };
    let shown = window.get_sheet_columns();
    let same_columns = shown.row_count() == N
        && shown
            .iter()
            .zip(columns)
            .enumerate()
            .all(|(i, (shown, (title, ..)))| {
                shown.title == *title && shown.sort_order == sort_order(i)
            });
    if !same_columns {
        let columns = columns
            .iter()
            .enumerate()
            .map(|(i, &(title, min_width, stretch))| {
                let mut column = TableColumn::default();
                column.title = title.into();
                column.min_width = min_width;
                column.horizontal_stretch = stretch;
                column.sort_order = sort_order(i);
                column
            });
        window.set_sheet_columns(model(columns));
    }
    let order = rules::sheet_order(rows, sort);
    let cells = window.get_sheet_cells();
    let same_rows = cells.row_count() == order.len()
        && cells.iter().zip(&order).all(|(shown, &i)| {
            shown
                .iter()
                .map(|item| item.text)
                .eq(rows[i].iter().map(SharedString::from))
        });
    if !same_rows {
        let item = |text: &String| StandardListViewItem::from(text.as_str());
        window.set_sheet_cells(model(
            order.iter().map(|&i| model(rows[i].iter().map(item))),
        ));
        window.set_sheet_row(-1);
    }
}

/// Hands the window's callbacks to `on`, which runs a function of the app and applies the action it returns.
pub(crate) fn connect(window: &MailWindow, on: fn(Ask) -> bool) {
    let act = move |action: UiAction| on(Box::new(move |_| vec![action]));
    window.on_key(move |text, command, alt| {
        let press = press(&text, command, alt);
        on(one(move |app| {
            keys::action(&press?, app.focus, app.typing())
        }))
    });
    window.on_tool(move |i| {
        on(one(move |app| {
            let enabled = toolbar::enabled(app);
            let button = nth(toolbar::buttons(app), i)?;
            enabled.then_some(button.action)
        }));
    });
    window.on_search(move || {
        act(UiAction::StartSearch);
    });
    window.on_clear_selection(move || {
        act(UiAction::ClearSelection);
    });
    window.on_folder_clicked(move |i| {
        on(one(move |app| {
            let view = folder_at(app, i)?.view?;
            Some(UiAction::SelectView(view))
        }));
    });
    window.on_caret_clicked(move |i| {
        on(one(move |app| {
            let (_, account, path) = folder_at(app, i)?.branch?;
            Some(UiAction::ToggleFolder(account, path))
        }));
    });
    window.on_folder_menu(move |i, group, j| {
        on(one(move |app| {
            let entry = nth(folders::entries(app), i)?;
            let (_, enabled, action) = nth(nth(entry.menu(), group)?, j)?;
            enabled.then_some(action)
        }));
    });
    window.on_pinned_clicked(move |i| {
        on(one(move |app| {
            let pinned = nth(folders::pinned(app), i)?;
            Some(UiAction::SelectView(pinned.view?))
        }));
    });
    window.on_new_mail(move || {
        act(UiAction::NewMail(None));
    });
    window.on_sync(move || {
        act(UiAction::SyncNow);
    });
    window.on_toggle_history(move || {
        act(UiAction::ToggleHistory);
    });
    window.on_open_outbox(move || {
        act(UiAction::OpenOutbox);
    });
    window.on_retry_send(move |i| {
        on(one(move |app| {
            outbox_failed(app, i).map(|(account, id)| UiAction::RetrySend(account, id))
        }));
    });
    window.on_edit_outbox(move |i| {
        on(one(move |app| {
            outbox_failed(app, i).map(|(account, id)| UiAction::EditOutbox(account, id))
        }));
    });
    window.on_row_clicked(move |i, extend, toggle| {
        let row = usize::try_from(i).unwrap_or_default();
        act(match (extend, toggle) {
            (true, _) => UiAction::ExtendSelection(row),
            (false, true) => UiAction::ToggleRowMark(row),
            (false, false) => UiAction::SelectRow(row),
        });
    });
    window.on_row_menu(move |i, group, j| {
        on(Box::new(move |app| {
            let Some((i, row)) = usize::try_from(i)
                .ok()
                .and_then(|i| Some((i, app.list.rows.get(i)?)))
            else {
                return Vec::new();
            };
            let Some((_, action)) = nth(
                nth(list::menu(row, app.shows_junk()), group).unwrap_or_default(),
                j,
            ) else {
                return Vec::new();
            };
            vec![UiAction::TargetRow(i), action]
        }));
    });
    window.on_drag_data(|row| slint::DataTransfer::from(SharedString::from(row.to_string())));
    window.on_drag_image(|count, subject, fill, ink| {
        let label = list::drag_label(usize::try_from(count).unwrap_or(1), &subject);
        drag_image(&label, fill, ink)
    });
    window.on_dragged_row(|data| {
        data.plain_text()
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(-1)
    });
    window.on_folder_dropped(move |i, row| {
        on(Box::new(move |app| {
            let (Ok(row), Some(view)) =
                (usize::try_from(row), folder_at(app, i).and_then(|f| f.view))
            else {
                return Vec::new();
            };
            vec![UiAction::TargetRow(row), UiAction::DropOn(view)]
        }));
    });
    window.on_list_filter_clicked(move |i| {
        let filter = usize::try_from(i).ok().and_then(|i| list::FILTERS.get(i));
        if let Some((_, filter)) = filter {
            act(UiAction::SetFilter(*filter));
        }
    });
    window.on_search_edited(move |text| {
        act(UiAction::SearchFor(text.into()));
    });
    window.on_search_accepted(move || {
        act(UiAction::SearchAccepted);
    });
    window.on_search_focus(move |focused| {
        act(UiAction::SearchFocused(focused));
    });
    window.on_list_scrolled(move |offset, height| {
        act(UiAction::ListViewport { offset, height });
    });
    window.on_move_filter(move |text| {
        act(UiAction::MoveFilter(text.into()));
    });
    window.on_move_accepted(move || {
        on(one(|app| {
            Some(UiAction::MoveTo(app.move_targets().first()?.to_string()))
        }));
    });
    window.on_move_chosen(move |i| {
        on(one(move |app| {
            let target = nth(app.move_targets(), i)?;
            Some(UiAction::MoveTo(target.to_string()))
        }));
    });
    window.on_escape(move || {
        act(UiAction::Escape);
    });
    window.on_close_dialog(move |dialog| {
        act(UiAction::Close(dialog_of(dialog)));
    });
    window.on_toggle_html(move || {
        act(UiAction::ToggleHtml);
    });
    window.on_toggle_original_colours(move || {
        act(UiAction::ToggleOriginalColours);
    });
    window.on_save_eml(move || {
        act(UiAction::SaveEml);
    });
    window.on_unsubscribe(move || {
        act(UiAction::Unsubscribe);
    });
    window.on_trash_unsubscribed(move || {
        act(UiAction::TrashUnsubscribed);
    });
    window.on_open_source(move || {
        act(UiAction::OpenSource);
    });
    window.on_save_attachment(move |i| {
        on(one(move |app| {
            let body = app.body.as_ref()?;
            let attachment = nth(&body.attachments, i)?;
            Some(UiAction::SaveAttachment(attachment.index))
        }));
    });
    window.on_save_attachment_as(move |i| {
        on(one(move |app| {
            let body = app.body.as_ref()?;
            let attachment = nth(&body.attachments, i)?;
            Some(UiAction::SaveAttachmentAs(attachment.index))
        }));
    });
    window.on_open_link(move |url| {
        on(one(move |_| {
            body::has_target(&url).then(|| UiAction::OpenUrl(url.into()))
        }));
    });
    let weak = window.as_weak();
    window.on_page_width(move |width| {
        let scale = weak.upgrade().map_or(1.0, |w| w.window().scale_factor());
        act(UiAction::HtmlWidth {
            scale,
            width: width.max(html::MIN_WIDTH),
        });
    });
    window.on_page_visible(move |top, bottom| {
        act(UiAction::HtmlVisible { top, bottom });
    });
    window.on_page_hover(move |x, y| {
        on(one(move |app| {
            let at = Some([x, y]);
            (html_view(app)?.hovered_at != at).then_some(UiAction::HtmlHover(at))
        }));
    });
    window.on_page_leave(move || {
        on(one(|app| {
            html_view(app)?
                .hovered_at
                .is_some()
                .then_some(UiAction::HtmlHover(None))
        }));
    });
    window.on_page_select(move |from_x, from_y, to_x, to_y| {
        on(one(move |app| {
            let at = ([from_x, from_y], [to_x, to_y]);
            (html_view(app)?.selected_at != Some(at)).then_some(UiAction::HtmlSelect {
                from: at.0,
                to: at.1,
            })
        }));
    });
    window.on_page_clicked(move |x, y| {
        on(Box::new(move |app| {
            let Some(view) = html_view(app) else {
                return Vec::new();
            };
            let mut actions = Vec::new();
            // A click clears the selection.
            if view.selection.is_some() {
                actions.push(UiAction::HtmlSelect {
                    from: [x, y],
                    to: [x, y],
                });
            }
            if let Some(url) = view.hover.as_deref().and_then(html::openable) {
                actions.push(UiAction::OpenUrl(url.to_string()));
            }
            actions
        }));
    });
    window.on_page_open_link(move || {
        on(one(|app| {
            let url = html::openable(html_view(app)?.hover.as_deref()?)?;
            Some(UiAction::OpenUrl(url.to_string()))
        }));
    });
    window.on_load_remote(move || {
        act(UiAction::LoadRemote);
    });
    window.on_forget_remote(move |domain| {
        act(UiAction::ForgetRemote(domain.into()));
    });
    window.on_save_account(move |fields| {
        act(UiAction::SaveAccount(account_fields(fields)));
    });
    window.on_account_smtp_help(move || {
        act(UiAction::OpenUrl(account::SMTP_DOCS.into()));
    });
    window.on_menu_item(move |action| {
        on(one(move |app| menu::action(action, app)));
    });
    window.on_open_rules_file(move || {
        act(UiAction::OpenRulesFile);
    });
    window.on_confirm_apply_rule(move || {
        act(UiAction::ConfirmApplyRule);
    });
    window.on_folder_edited(move |text| {
        act(UiAction::FolderName(text.into()));
    });
    window.on_folder_accepted(move || {
        on(one(|app| {
            let (_, enabled, mode) = folders::question(app)?.buttons.into_iter().next()?;
            enabled.then_some(UiAction::FolderConfirm(mode))
        }));
    });
    window.on_folder_chosen(move |i| {
        on(one(move |app| {
            let (_, enabled, mode) = nth(folders::question(app)?.buttons, i)?;
            enabled.then_some(UiAction::FolderConfirm(mode))
        }));
    });
    window.on_approve_rule(move |i| {
        on(one(move |app| {
            let p = proposal(app, i)?;
            Some(if p.list {
                UiAction::ApproveList(p.name.clone())
            } else {
                UiAction::ApproveRule(p.name.clone())
            })
        }));
    });
    window.on_approve_forward(move |i| {
        on(one(move |app| {
            let line = nth(&app.rules.forwards, i)?;
            line.approve
                .then(|| UiAction::ApproveRule(line.name.clone()))
        }));
    });
    window.on_trust_authserv(move |i| {
        on(one(move |app| {
            let (account, id) = nth(&app.rules.offers, i)?.clone();
            Some(UiAction::TrustAuthserv { account, id })
        }));
    });
    window.on_reject_rule(move |i| {
        on(one(move |app| {
            let p = proposal(app, i)?;
            Some(if p.list {
                UiAction::RejectList(p.name.clone())
            } else {
                UiAction::RejectRule(p.name.clone())
            })
        }));
    });
    window.on_reply(move || {
        act(UiAction::Reply(ReplyTo::Sender));
    });
    window.on_reply_all(move || {
        act(UiAction::Reply(ReplyTo::All));
    });
    window.on_reply_list(move || {
        act(UiAction::Reply(ReplyTo::List));
    });
    window.on_forward(move || {
        act(UiAction::Forward);
    });
    window.on_edit_draft(move || {
        act(UiAction::EditComposeDraft);
    });
    window.on_edit_shown_rule(move || {
        on(Box::new(|app: &App| {
            let name = app.body.as_ref().and_then(|b| b.provenance.first());
            name.map(|entry| {
                vec![
                    UiAction::SelectView(View::Rules),
                    UiAction::EditRule(entry.rule_name.clone()),
                ]
            })
            .unwrap_or_default()
        }));
    });
    window.on_move_back(move || {
        act(UiAction::MoveBack);
    });
    window.on_toggle_provenance(move || {
        act(UiAction::ToggleProvenance);
    });
    window.on_review_proposals(move || {
        act(UiAction::SelectView(View::Rules));
    });
    window.on_toggle_why(move || {
        act(UiAction::ToggleWhy);
    });
    window.on_rule_from(move || {
        on(one(|app| {
            let message = app.body.as_ref()?.message.as_ref()?;
            Some(UiAction::RuleFrom(message.from_addr.clone()?))
        }));
    });
    window.on_new_rule(move || {
        act(UiAction::NewRule);
    });
    window.on_edit_rule(move |i| {
        on(one(move |app| {
            Some(UiAction::EditRule(rule_line(app, i)?.name.clone()))
        }));
    });
    connect_editor(window, on);
    connect_preferences(window, on);
    connect_composer(&window.global::<ComposeState>(), ComposeTarget::Pane, on);
    window.on_edit_proposal(move |i| {
        on(one(move |app| {
            let p = proposal(app, i)?;
            (!p.list).then(|| UiAction::EditRule(p.name.clone()))
        }));
    });
    window.on_set_enabled(move |i, enabled| {
        on(one(move |app| {
            let rule = rule_line(app, i)?;
            Some(UiAction::SetRuleEnabled(rule.name.clone(), enabled))
        }));
    });
    window.on_rule_drag_data(|row| {
        let row = usize::try_from(row).unwrap_or_default();
        slint::DataTransfer::from(SharedString::from(rules::drag_data(row)))
    });
    window.on_dragged_rule(|data| {
        (data.plain_text().ok())
            .and_then(|text| rules::dragged_row(&text))
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1)
    });
    window.on_rule_dropped(move |from, to, below| {
        on(one(move |app| {
            let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
            let filter = &app.rules_filter;
            rules::dropped(&app.rules.lines, app.sheet_sort, filter, from, to, below)
        }));
    });
    window.on_purge_trash(move || {
        act(UiAction::PurgeTrash);
    });
    window.on_undo(move || {
        act(UiAction::Undo);
    });
    window.on_undo_row(move |i| {
        on(one(move |app| {
            let order = rules::sheet_order(&rules::activity_cells(app), app.sheet_sort);
            let (account, entry) = app.activity_log.get(*nth(&order, i)?)?;
            let account = app.accounts.iter().position(|a| a.name == *account)?;
            Some(UiAction::UndoAction(account, entry.action_id?))
        }));
    });
    window.on_send_now(move || {
        act(UiAction::SendNow);
    });
    window.on_toast_hover(move |hovered| {
        act(UiAction::ToastHover(hovered));
    });
    window.on_restore(move |i| {
        on(one(move |app| {
            let order = rules::sheet_order(&rules::trash_cells(app), app.sheet_sort);
            let row = &app.trash[*nth(&order, i)?];
            Some(UiAction::Restore(row.account, row.entry.path.clone()))
        }));
    });
    window.on_filter_rules(move |text| {
        act(UiAction::FilterRules(text.into()));
    });
    window.on_sort_sheet(move |column, ascending| {
        if let Ok(column) = usize::try_from(column) {
            act(UiAction::SortSheet(SheetSort { column, ascending }));
        }
    });
    window.on_open_update(move || {
        on(one(|app| {
            let version = app.newer_release()?;
            Some(UiAction::OpenUrl(crate::update::release_url(version)))
        }));
    });
}

/// The `index`th of `items`, as the window's callbacks number them.
fn nth<T>(items: impl IntoIterator<Item = T>, index: i32) -> Option<T> {
    items.into_iter().nth(usize::try_from(index).ok()?)
}

/// The account and outbox id of the failed message the outbox dialog shows at `index`, for Retry and Edit.
fn outbox_failed(app: &App, index: i32) -> Option<(usize, String)> {
    nth(status::outbox_rows(app), index)?.retry
}

/// The rule the Rules table shows at `index`, in its filtered and sorted order.
fn rule_line(app: &App, index: i32) -> Option<&rules::RuleLine> {
    let shown = rules::shown_rules(&app.rules.lines, app.sheet_sort, &app.rules_filter);
    app.rules.lines.get(*nth(&shown, index)?)
}

/// The name of the proposal the Rules view shows at `index`.
fn proposal(app: &App, index: i32) -> Option<&rules::Proposal> {
    let shown = rules::shown_proposals(&app.rules.proposals, &app.rules_filter);
    app.rules.proposals.get(*nth(&shown, index)?)
}

/// A pill with `label`, drawn from SVG with the window's own fonts.
fn drag_image(label: &str, fill: slint::Color, ink: slint::Color) -> slint::Image {
    let hex = |c: slint::Color| format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
    // ponytail: width from an average glyph width, not measured; a long subject may get a little extra padding.
    let width = 24 + 7 * label.chars().count();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="28"><rect width="{width}" height="28" rx="14" fill="{fill}"/><text x="{x}" y="18.5" text-anchor="middle" font-family="Hanken Grotesk" font-weight="600" font-size="13" fill="{ink}">{text}</text></svg>"#,
        x = width / 2,
        fill = hex(fill),
        ink = hex(ink),
        text = postvak_core::notify::escape_markup(label),
    );
    slint::Image::load_from_svg_data(svg.as_bytes()).unwrap_or_default()
}

/// The shown message's HTML view.
fn html_view(app: &App) -> Option<&HtmlState> {
    app.body.as_ref()?.html_view.as_ref()
}

/// The folder entry the pane shows at `index`.
fn folder_at(app: &App, index: i32) -> Option<FolderEntry> {
    match nth(folders::entries(app), index)? {
        Entry::Folder(folder) => Some(folder),
        _ => None,
    }
}

fn folder_item(entry: &Entry) -> FolderItem {
    match entry {
        Entry::Folder(folder) => folder_row(folder),
        Entry::Account {
            name,
            busy,
            note,
            error,
            gap,
            tint,
            ..
        } => FolderItem {
            kind: FolderKind::Account,
            menu_head: model(choices(&entry.menu()[0])),
            menu_tail: model(choices(&entry.menu()[1])),
            label: name.into(),
            name: name.into(),
            tint: i32::try_from(*tint).unwrap_or_default(),
            busy: *busy,
            note: note.unwrap_or_default().into(),
            gap: *gap,
            error: error.as_deref().unwrap_or_default().into(),
            ..FolderItem::default()
        },
        Entry::Separator => FolderItem {
            kind: FolderKind::Separator,
            ..FolderItem::default()
        },
    }
}

/// `sync` for folder rows. Their menus are models, which compare by identity, so a row keeps the shown menus while
/// they offer the same choices; otherwise every row would differ and the window draw again on every tick.
fn sync_folders(
    current: ModelRc<FolderItem>,
    mut items: Vec<FolderItem>,
    set: impl FnOnce(ModelRc<FolderItem>),
) {
    for (item, shown) in items.iter_mut().zip(current.iter()) {
        if item.menu_head.iter().eq(shown.menu_head.iter()) {
            item.menu_head = shown.menu_head;
        }
        if item.menu_tail.iter().eq(shown.menu_tail.iter()) {
            item.menu_tail = shown.menu_tail;
        }
    }
    sync(current, items, set);
}

fn choices<T>(items: &[(String, bool, T)]) -> Vec<MenuChoice> {
    let choice = |(title, enabled, _): &(String, bool, T)| MenuChoice {
        title: title.into(),
        enabled: *enabled,
    };
    items.iter().map(choice).collect()
}

fn folder_row(folder: &FolderEntry) -> FolderItem {
    let [head, tail] = folder.menu();
    FolderItem {
        kind: FolderKind::Folder,
        icon: folder.icon.into(),
        label: folder.label.as_str().into(),
        count: folder.count.as_deref().unwrap_or_default().into(),
        name: folder.name.as_str().into(),
        indent: i32::try_from(folder.indent()).unwrap_or_default(),
        path: folder.path.as_deref().unwrap_or_default().into(),
        selected: folder.selected,
        caret: folder.caret().unwrap_or_default().into(),
        caret_name: folder.caret_name().unwrap_or_default().into(),
        droppable: matches!(folder.view, Some(View::Folder { .. })),
        menu_head: model(choices(&head)),
        menu_tail: model(choices(&tail)),
        ..FolderItem::default()
    }
}

fn status_line(line: status::Line, accounts: &[state::Account]) -> StatusLine {
    StatusLine {
        headline: status::headline(&line, accounts).into(),
        syncing: accounts.iter().any(state::Account::busy),
        text: line.text.into(),
        dot: match line.dot {
            None => Dot::None,
            Some(status::Dot::Failed) => Dot::Failed,
            Some(status::Dot::UpToDate) => Dot::UpToDate,
            Some(status::Dot::Offline) => Dot::Offline,
        },
        failed: line.failed,
        progress: line.progress.unwrap_or(-1.0),
        outbox: line.outbox,
    }
}

/// A key event's text as the keymap reads it; None for a key it has no use for.
fn press(text: &str, command: bool, alt: bool) -> Option<Press> {
    use slint::platform::Key as Slint;
    let mut chars = text.chars();
    let (Some(first), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let named = [
        (Slint::Backspace, Named::Backspace),
        (Slint::Delete, Named::Delete),
        (Slint::DownArrow, Named::Down),
        (Slint::Return, Named::Enter),
        (Slint::Escape, Named::Escape),
        (Slint::LeftArrow, Named::Left),
        (Slint::RightArrow, Named::Right),
        (Slint::Tab, Named::Tab),
        (Slint::UpArrow, Named::Up),
    ];
    let key = match named.into_iter().find(|(key, _)| char::from(*key) == first) {
        Some((_, named)) => Key::Named(named),
        // Other keys without text arrive as characters in Unicode's private use area.
        None if ('\u{E000}'..='\u{F8FF}').contains(&first) || first.is_control() => return None,
        None => Key::Text(text.into()),
    };
    Some(Press { key, command, alt })
}

fn preference(theme: config::Theme) -> ThemePreference {
    match theme {
        config::Theme::Dark => ThemePreference::Dark,
        config::Theme::Light => ThemePreference::Light,
        config::Theme::System => ThemePreference::System,
    }
}

fn dialog_of(dialog: Dialog) -> state::Dialog {
    match dialog {
        Dialog::Help => state::Dialog::Help,
        Dialog::Unsaved => state::Dialog::Unsaved,
        Dialog::ApplyConfirm => state::Dialog::ApplyConfirm,
        Dialog::Rule => state::Dialog::Rule,
        Dialog::Folder => state::Dialog::Folder,
        Dialog::Account => state::Dialog::Account,
        Dialog::About => state::Dialog::About,
        Dialog::Preferences => state::Dialog::Preferences,
        Dialog::Source => state::Dialog::Source,
        Dialog::Move => state::Dialog::Move,
        Dialog::Outbox => state::Dialog::Outbox,
        Dialog::History => state::Dialog::History,
    }
}

fn pane(focus: Focus) -> Pane {
    match focus {
        Focus::Body => Pane::Body,
        Focus::Folders => Pane::Folders,
        Focus::List => Pane::List,
    }
}
