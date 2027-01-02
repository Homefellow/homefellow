"""Exact core unit tests for local feedback. Public CI selection is independent."""
from pathlib import Path
import re


# Keep this table explicit. For each entry check that the test exercises
# a function in the named module and asserts the intended behavior.
# Exclude test-file edits. A sample cannot cover a changed test module.
BY_SOURCE = {
    "access.rs": ("tests::home::a_delivery_needs_the_admitted_copy_even_outside_a_write",),
    "agenda.rs": (
        "tests::agenda::an_event_with_nobody_said_is_its_calendars_persons",
        "tests::agenda::cancelled_and_gone_are_left_out_unless_asked_for",
    ),
    "apps.rs": (
        "apps::tests::the_role_and_each_screen_switch_apply_before_local_registration",
        "tests::home::first_household_apps_depend_only_on_the_starting_roster",
    ),
    "ask/catalog.rs": ("ask::catalog::tests::broken_model_catalog_is_caught",),
    "ask/chat.rs": ("ask::chat::question_tests::a_question_too_long_has_its_own_refusal",),
    "ask/engine.rs": (
        "ask::tests::a_damaged_cache_starts_the_turn_again_from_its_question",
        "ask::tests::a_question_answered_with_one_lookup",
    ),
    "ask/guidance.rs": ("ask::tests::the_guidance_says_who_is_asking_and_what_each_person_is",),
    "ask/hub.rs": ("ask::hub::tests::every_lookup_is_a_function_tool_from_its_one_description",),
    "ask/ownership.rs": (
        "ask::tests::questions_chats_and_settings_are_checked",
        "ask::tests::review_card_is_personal_and_leaves_the_other_cards_alone",
    ),
    "ask/proposals/chart.rs": (
        "ask::tests::chore_cards::replacing_a_goal_is_never_an_auto_add_and_a_stale_card_cannot_replace_a_new_goal",
    ),
    "ask/proposals/completion.rs": (
        "ask::tests::chore_cards::implicit_task_rechecks_eligible_chart_rows_and_keeps_the_reviewed_day",
    ),
    "ask/proposals/lists.rs": (
        "ask::tests::a_stale_item_refuses_the_whole_list_card",
        "ask::tests::review_card_allows_another_shopper_to_add_but_rechecks_a_rename_or_later_tick",
    ),
    "ask/proposals/selection.rs": ("ask::tests::review_card_rechecks_a_task_after_a_correction_or_another_match",),
    "ask/telemetry.rs": (
        "ask::telemetry::tests::the_log_keeps_counts_and_refuses_words",
        "ask::telemetry::tests::the_log_stays_small",
    ),
    "ask/tools.rs": (
        "ask::tools::tests::a_matching_note_is_evidence_and_opens_its_own_record",
        "ask::tools::tests::misses_and_invalid_arguments_show_nothing",
    ),
    "ask/turn.rs": (
        "ask::tests::after_a_tied_page_only_the_next_user_turn_can_select_a_target",
        "ask::tests::list_targets::list_targets_hold_ambiguous_reads_and_writes_for_the_rest_of_the_turn",
    ),
    "birthdays.rs": (
        "birthdays::tests::the_next_birthday_includes_today_and_never_supplies_a_missing_year",
        "tests::birthdays::a_birthday_follows_its_person_and_leaves_the_family_s_edits_alone",
    ),
    "calendar/judge.rs": (
        "tests::calendar_review::f_a_range_read_in_parts_judges_gone_once_over_the_whole_pass",
        "tests::skips::an_occurrence_only_partly_inside_the_range_is_never_skipped",
    ),
    "calendar/mod.rs": ("calendar::tests::links_are_ours_only_when_exact",),
    "calendar/reading.rs": (
        "tests::calendar::a_token_makes_a_reading_safe_to_deliver_twice",
        "tests::calendar_notes::notes_are_read_changed_and_removed_as_the_calendar_has_them_and_reach_the_other_phone",
    ),
    "chores.rs": (
        "tests::lists_chores::stars_count_for_the_child_and_the_family_and_reset_when_each_is_given",
        "tests::lists_chores::two_children_ticking_at_once_and_the_same_tick_twice_count_once",
    ),
    "chores/earnings.rs": (
        "tests::lists_chores::merge_stars::competing_moves_cannot_fork_one_earning",
        "tests::lists_chores::merge_stars::spent_stars_do_not_return_when_the_tick_moves",
    ),
    "chores/review.rs": (
        "tests::lists_chores::a_repeated_duplicate_tick_does_not_earn_a_new_star_after_take_back",
        "tests::lists_chores::chart_choices_follow_the_reviewed_assignment_and_the_goal_slot",
    ),
    "colours.rs": (
        "tests::lists_chores::everyone_has_a_colour_in_the_order_they_were_added_and_a_picked_one_is_kept",
    ),
    "contacts.rs": (
        "tests::contacts::a_childs_phone_reads_the_address_book_and_a_family_screen_neither_reads_nor_changes_it",
        "tests::contacts::households_their_tags_and_cards_are_changed_on_two_phones_and_converge",
    ),
    "contacts_csv.rs": (
        "contacts_csv::tests::too_many_rows_or_columns_are_refused",
        "contacts_csv::tests::writing_quotes_what_needs_it_and_defuses_formulas",
        "tests::contacts::a_preview_says_what_an_import_does_and_importing_again_records_nothing",
        "tests::contacts::importing_requires_the_same_options_rows_and_file_as_the_review",
    ),
    "copy.rs": ("tests::cases::copy_selection_stays_fixed_while_a_second_connection_learns_a_receipt",),
    "deleting.rs": ("tests::deleting::two_phones_agree_on_a_delete_and_its_undo_even_with_an_edit_between",),
    "device/copies/backup/coverage.rs": ("tests::backup::backup_coverage_requires_every_automatic_condition",),
    "device/gaps.rs": ("device::gaps::tests::ranges_join_meet_and_part",),
    "device/hub.rs": (
        "device::hub::tests::a_hub_job_can_be_resumed_only_for_its_own_question",
        "device::hub::tests::a_photo_search_is_checked_and_written_one_way",
    ),
    "due.rs": (
        "tests::fixes::a_todo_timed_from_something_ended_stops_showing_and_says_why",
        "tests::todos::month_ends_a_skipped_round_and_a_first_due_date",
    ),
    "edits.rs": (
        "edits::tests::a_field_keeps_when_missing_empties_on_null_and_sets_on_a_value",
        "edits::tests::text_is_trimmed_composed_and_bounded",
    ),
    "event_view.rs": (
        "tests::screens::one_event_by_id_is_as_the_agenda_shows_it_with_what_only_its_sheet_needs",
        "tests::screens::the_todos_tied_to_an_event_or_one_occurrence_are_in_the_due_lists_order",
    ),
    "events.rs": (
        "tests::event_edits::a_reassigned_event_rechecks_the_sheet_after_sync_and_preserves_the_reassignment_on_undo",
        "tests::event_edits::homefellows_own_event_is_changed_and_removed_and_a_calendars_is_refused",
    ),
    "family_screen.rs": (
        "tests::lists_chores::a_screen_ticks_adds_and_says_who_did_it_and_refuses_the_rest",
        "tests::lists_chores::private_lists_and_family_screen_privacy_apply_on_shared_and_personal_family_screen",
    ),
    "home/areas.rs": (
        "home::areas::tests::moving_one_of_two_custom_appliances_changes_only_its_kitchen_appearance",
        "home::areas::tests::no_motor_or_pet_assumptions_and_only_an_explicit_policy_suppresses_a_suggestion",
    ),
    "home/fields.rs": ("tests::home::a_custom_detail_cannot_shadow_a_protected_field_even_from_an_older_client",),
    "home/installation.rs": (
        "tests::home::an_installation_lookup_prefers_the_saved_date_and_preserves_uncertain_details",
    ),
    "home/service.rs": (
        "tests::home::maintenance_can_finish_only_selected_repeats_in_one_undoable_visit",
        "tests::home::maintenance_rechecks_the_task_date_skip_and_appointment_before_any_write",
    ),
    "home/supplies.rs": (
        "tests::home::restock_uses_only_the_current_supply_and_the_chosen_list",
        "tests::home::supply_choices_follow_the_kind_and_preserve_hidden_facts",
    ),
    "home/types.rs": (
        "tests::home::adding_an_entity_is_one_entry_with_its_columns_and_undo_takes_it_away",
        "tests::home::details_typed_by_kind_and_free_form_each_one_line",
    ),
    "home/views.rs": (
        "tests::home::a_page_reader_cannot_pair_old_values_with_a_newer_revision",
        "tests::screens::homes_lists_carry_each_rows_second_line_and_whats_gone",
    ),
    "home/writes.rs": (
        "tests::home::form_edit_is_atomic_on_invalid_answers_interruption_retry_and_undo",
        "tests::home::household_weather_location_coarsens_coordinates_and_validates_bounds",
    ),
    "keys.rs": ("keys::tests::memory_store_keeps_and_forgets",),
    "labels.rs": (
        "labels::tests::labels_come_from_ids_or_the_list",
        "labels::tests::reward_stars_are_offered_from_the_core",
    ),
    "limits.rs": (
        "tests::lists_chores::a_childs_device_changes_no_ones_role_or_whether_they_live_here",
        "tests::lists_chores::a_childs_device_ticks_and_adds_but_sets_nothing",
    ),
    "lists.rs": (
        "lists::tests::a_broken_list_is_caught",
        "lists::tests::the_brand_lists_read_and_are_sound",
        "lists::tests::the_vehicle_lists_read_and_are_sound",
    ),
    "lookups.rs": (
        "lookups::tests::untagged::lists_and_chores_lookups_respect_privacy",
        "lookups::tests::untagged::lookups_for_outside_the_household_leave_out_what_is_private",
    ),
    "merge.rs": (
        "tests::contacts::merge_moves_only_live_contact_links_and_undo_restores_them",
        "tests::lists_chores::merge_stars::v1_merge_replays_the_destination_add_and_undo_restores_the_original_reset",
    ),
    "notify.rs": (
        "tests::fixes::a_moved_date_replaces_its_notification_and_marking_nothing_gone_is_refused",
        "tests::notify::notifications_for_my_todos_and_nobodys_if_im_an_adult",
    ),
    "occurrences.rs": ("tests::occurrences::two_days_before_a_weekly_practice_each_week_moved_and_skipped",),
    "photos.rs": (
        "tests::photos::a_personal_tablet_reads_only_frames_until_it_leaves_the_family_screen",
        "tests::photos::retrying_an_already_selected_photo_or_like_cannot_reverse_a_later_removal",
    ),
    "questions.rs": (
        "tests::questions::guided_list_completion_and_not_sure_do_not_claim_none",
        "tests::questions::guided_review_accepts_only_the_offered_subjects_and_ignores_unrelated_changes",
    ),
    "rebuild.rs": (
        "tests::lists_chores::rebuild_preserves_sync_restart_after_a_gap",
        "tests::review::a_store_equals_its_rebuild_when_a_devices_first_entry_is_missing",
    ),
    "registration.rs": (
        "registration::tests::due_two_weeks_before_the_month_ends_or_the_day",
        "registration::tests::previous_registration_stays_visible_without_offering_a_past_renewal",
    ),
    "repeats.rs": (
        "repeats::tests::a_time_skipped_or_repeated_by_the_clocks_in_london_takes_rfc_5545s_answer",
        "repeats::tests::an_occurrence_moved_in_from_far_outside_the_range_is_found",
    ),
    "repeats/rule.rs": (
        "tests::screens::a_repeat_is_described_in_parts_a_screen_can_word",
        "tests::screens::the_agenda_says_how_each_item_repeats",
    ),
    "rights.rs": (
        "tests::rights_review::a_device_row_is_its_own_devices",
        "tests::rights_review::only_the_sender_sets_a_calendars_shown_as_at_the_door_and_on_arrival",
    ),
    "search.rs": (
        "tests::search::equipment_search_uses_only_current_public_descriptors",
        "tests::search::related_search_follows_only_live_links_for_the_requested_job",
    ),
    "sending.rs": (
        "tests::sending::busy_only_sends_times_and_nothing_else_from_then_on",
        "tests::sending::unreadable_calendar_visibility_never_expands_sharing",
    ),
    "today_board.rs": (
        "tests::lists_chores::today_board_defaults_presets_roles_and_sync",
        "today_board::tests::resolve_filters_disabled_apps_and_appends_new_ones_off",
    ),
    "who_set.rs": ("tests::screens::who_set_a_line_is_the_change_that_stands_and_how_it_came",),
}
CASES = frozenset(name for cases in BY_SOURCE.values() for name in cases)


def select(path):
    """Ignore removed, renamed, symlinked or unknown files."""
    prefix = "crates/core/src/"
    cases = BY_SOURCE.get(path[len(prefix):]) if path.startswith(prefix) else None
    if not cases:
        return ()
    file = Path(path)
    return cases if file.is_file() and file.resolve() == file.absolute() else ()


def command(cases):
    """One exact Cargo invocation, enabling the heavier Ask agent only for its tests."""
    if not cases or len(cases) != len(set(cases)) or not CASES.issuperset(cases):
        raise ValueError("Expected distinct, known Rust core cases")
    agent = any(name.startswith("ask::tests::") for name in cases)
    features = ["--features", "agent"] if agent else []
    return ["cargo", "test", "--locked", "-p", "homefellow-core", *features, "--lib",
            "--", "--exact", "--format=pretty", "--color=never", *sorted(cases)]


def passed(log, cases):
    """Check a single complete libtest transcript. A missing filter can still exit zero."""
    lines = log.strip().splitlines()
    n = len(cases)
    if not n or len(lines) != n + 3 or len(set(cases)) != n or not CASES.issuperset(cases):
        return False
    return (lines[0] == f"running {n} test" + ("s" if n != 1 else "")
            and sorted(lines[1:-2]) == sorted(f"test {case} ... ok" for case in cases)
            and lines[-2] == ""
            and re.fullmatch(rf"test result: ok\. {n} passed; 0 failed; 0 ignored; 0 measured; "
                             r"\d+ filtered out; finished in \d+(?:\.\d+)?s", lines[-1]) is not None)
