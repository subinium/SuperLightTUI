//! Capability model, blitter ladder and host / multiplexer policy tests.

use super::*;
use crate::context::terminal_is_remote_env;

#[test]
fn graphics_emission_requires_protocol_support() {
    let unsupported = GraphicsEmissionSupport {
        real_terminal: true,
        capabilities: Capabilities::default(),
        force_kitty: false,
        force_sixel: false,
        force_iterm: false,
    };
    assert!(!unsupported.should_emit_kitty());
    assert!(!unsupported.should_emit_sprixel(SprixelProtocol::Sixel));
    assert!(!unsupported.should_emit_sprixel(SprixelProtocol::Iterm2));
    assert!(!unsupported.should_emit_sprixel(SprixelProtocol::Unknown));

    let sixel = GraphicsEmissionSupport {
        capabilities: Capabilities {
            sixel: true,
            ..Capabilities::default()
        },
        ..unsupported
    };
    assert!(sixel.should_emit_sprixel(SprixelProtocol::Sixel));

    let forced = GraphicsEmissionSupport {
        force_kitty: true,
        force_iterm: true,
        ..unsupported
    };
    assert!(forced.should_emit_kitty());
    assert!(forced.should_emit_sprixel(SprixelProtocol::Iterm2));
}

// ---- Capability probe / blitter ladder (issue #264) ----

#[test]
fn blitter_support_default_is_conservative() {
    let b = BlitterSupport::default();
    assert!(b.half);
    assert!(b.quad);
    assert!(!b.sextant);
}

#[test]
fn capabilities_default_is_all_false_but_half_block() {
    let c = Capabilities::default();
    assert!(!c.truecolor);
    assert!(!c.sixel);
    assert!(!c.iterm2);
    assert!(!c.kitty_graphics);
    assert!(!c.kitty_keyboard);
    assert!(!c.sync_output);
    // With nothing negotiated the ladder must still resolve to half-block.
    assert_eq!(c.best_blitter(), Blitter::HalfBlock);
}

#[test]
fn best_blitter_ladder_table() {
    let kitty = Capabilities {
        kitty_graphics: true,
        ..Default::default()
    };
    assert_eq!(kitty.best_blitter(), Blitter::Kitty);

    let sixel = Capabilities {
        sixel: true,
        ..Default::default()
    };
    assert_eq!(sixel.best_blitter(), Blitter::Sixel);

    let iterm2 = Capabilities {
        iterm2: true,
        ..Default::default()
    };
    assert_eq!(iterm2.best_blitter(), Blitter::Iterm2);

    // iTerm2 sits below Sixel: a host advertising both prefers Sixel.
    let sixel_and_iterm2 = Capabilities {
        sixel: true,
        iterm2: true,
        ..Default::default()
    };
    assert_eq!(sixel_and_iterm2.best_blitter(), Blitter::Sixel);

    let sextant = Capabilities {
        blitters: BlitterSupport {
            sextant: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(sextant.best_blitter(), Blitter::Sextant);

    assert_eq!(Capabilities::default().best_blitter(), Blitter::HalfBlock);
}

#[test]
fn best_blitter_precedence_kitty_over_everything() {
    let all = Capabilities {
        kitty_graphics: true,
        sixel: true,
        blitters: BlitterSupport {
            sextant: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(all.best_blitter(), Blitter::Kitty);

    let sixel_and_sextant = Capabilities {
        sixel: true,
        blitters: BlitterSupport {
            sextant: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(sixel_and_sextant.best_blitter(), Blitter::Sixel);
}

#[test]
fn best_blitter_never_picks_unsupported_protocol() {
    // Exhaustive sweep over field combinations: the resolver must never
    // return Kitty without kitty_graphics, nor Sixel without sixel, etc.
    for kitty in [false, true] {
        for sixel in [false, true] {
            for iterm2 in [false, true] {
                for sextant in [false, true] {
                    let caps = Capabilities {
                        kitty_graphics: kitty,
                        sixel,
                        iterm2,
                        blitters: BlitterSupport {
                            sextant,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    match caps.best_blitter() {
                        Blitter::Kitty => assert!(kitty),
                        Blitter::Sixel => assert!(sixel && !kitty),
                        Blitter::Iterm2 => assert!(iterm2 && !sixel && !kitty),
                        Blitter::Sextant => {
                            assert!(sextant && !iterm2 && !sixel && !kitty)
                        }
                        Blitter::HalfBlock => {
                            assert!(!kitty && !sixel && !iterm2 && !sextant)
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn terminal_query_guard_rejects_unsafe_hosts() {
    assert!(terminal_query_allowed(
        true,
        true,
        "xterm-256color",
        None,
        false,
        false
    ));
    assert!(!terminal_query_allowed(
        true,
        false,
        "xterm-256color",
        None,
        false,
        false
    ));
    assert!(!terminal_query_allowed(
        false,
        true,
        "xterm-256color",
        None,
        false,
        false
    ));
    assert!(!terminal_query_allowed(
        true, true, "dumb", None, false, false
    ));
    assert!(!terminal_query_allowed(
        true,
        true,
        "screen-256color",
        Some(MultiplexerKind::Screen),
        false,
        false
    ));
    assert!(!terminal_query_allowed(true, true, "", None, false, false));
}

#[test]
fn terminal_query_guard_honors_force_and_disable_precedence() {
    assert!(terminal_query_allowed(
        true,
        true,
        "dumb",
        Some(MultiplexerKind::Tmux),
        true,
        false
    ));
    assert!(!terminal_query_allowed(
        true,
        true,
        "xterm-kitty",
        None,
        true,
        true
    ));
}

#[test]
fn automatic_query_hosts_require_a_real_terminal_identity() {
    assert!(!terminal_query_host_is_identified_env(
        "xterm-256color",
        false,
        false
    ));
    assert!(terminal_query_host_is_identified_env(
        "xterm-256color",
        true,
        false
    ));
    assert!(terminal_query_host_is_identified_env(
        "xterm-kitty",
        false,
        false
    ));
    assert!(terminal_query_host_is_identified_env("foot", false, false));
    assert!(!terminal_query_host_is_identified_env(
        "xterm-256color",
        true,
        true
    ));
}

#[test]
fn remote_env_does_not_treat_inherited_outer_identity_as_endpoint_proof() {
    assert!(terminal_is_remote_env(true, false, false));
    assert!(terminal_is_remote_env(false, true, false));
    assert!(terminal_is_remote_env(false, false, true));
    assert!(!terminal_is_remote_env(false, false, false));

    assert!(!term_is_kitty_graphics_host_env(
        "xterm-256color",
        "wezterm",
        None,
        true,
        false
    ));
    assert!(term_is_kitty_graphics_host_env(
        "xterm-kitty",
        "wezterm",
        None,
        true,
        false
    ));
    assert!(!term_is_sixel_host_env(
        "xterm-256color",
        "ghostty",
        None,
        true,
        false
    ));
    assert!(!term_is_iterm_host_env("iterm.app", None, true, false));
    assert!(term_is_iterm_host_env("iterm.app", None, true, true));
}

/// #441: tmux before 3.5 marks a VS16 cluster's padding one column too far
/// right; 3.5 fixed it. An unknown version is treated as affected.
#[test]
fn tmux_vs16_padding_bug_is_detected_by_version() {
    for version in ["3.4", "3.3a", "3.2", "2.9a", "3"] {
        assert!(
            tmux_version_misplaces_vs16_padding("tmux", version),
            "{version}"
        );
    }
    for version in ["3.5", "3.5a", "3.6", "3.10", "next-3.6", "4.0"] {
        assert!(
            !tmux_version_misplaces_vs16_padding("tmux", version),
            "{version}"
        );
    }
    assert!(tmux_version_misplaces_vs16_padding("tmux", ""));
    assert!(tmux_version_misplaces_vs16_padding("tmux", "master"));
    assert!(tmux_version_misplaces_vs16_padding("", "3.5a"));
    assert!(tmux_version_misplaces_vs16_padding("ghostty", "1.2.0"));
}

#[test]
fn terminal_multiplexer_detection_is_conservative() {
    assert_eq!(
        terminal_multiplexer_env("tmux-256color", false, false, false, false),
        Some(MultiplexerKind::Tmux)
    );
    assert_eq!(
        terminal_multiplexer_env("screen-256color", false, false, false, false),
        Some(MultiplexerKind::Screen)
    );
    assert_eq!(
        terminal_multiplexer_env("xterm-256color", false, false, true, false),
        Some(MultiplexerKind::Zellij)
    );
    assert_eq!(
        terminal_multiplexer_env("xterm-256color", false, false, false, true),
        Some(MultiplexerKind::Zellij)
    );
    assert_eq!(
        terminal_multiplexer_env("xterm-kitty", false, false, false, false),
        None
    );
    assert_eq!(
        terminal_multiplexer_env("tmux-256color", true, false, true, true),
        Some(MultiplexerKind::Tmux),
        "the innermost TERM identity wins over inherited variables"
    );
    // Issue #446: tmux with `default-terminal "screen-256color"`.
    assert_eq!(
        terminal_multiplexer_env("screen-256color", true, false, false, false),
        Some(MultiplexerKind::Tmux)
    );
    // GNU screen nested inside tmux keeps the screen identity.
    assert_eq!(
        terminal_multiplexer_env("screen-256color", true, true, false, false),
        Some(MultiplexerKind::Screen)
    );
}

#[test]
fn multiplexer_protocol_policy_is_explicit_and_disable_wins_force() {
    for multiplexer in [MultiplexerKind::Tmux, MultiplexerKind::Screen] {
        for protocol in [
            TerminalProtocol::Queries,
            TerminalProtocol::SynchronizedOutput,
            TerminalProtocol::KittyGraphics,
            TerminalProtocol::Sixel,
            TerminalProtocol::Iterm2,
            TerminalProtocol::KittyKeyboard,
        ] {
            assert!(!terminal_protocol_allowed(
                Some(multiplexer),
                protocol,
                false,
                false
            ));
            assert!(terminal_protocol_allowed(
                Some(multiplexer),
                protocol,
                true,
                false
            ));
            assert!(!terminal_protocol_allowed(
                Some(multiplexer),
                protocol,
                true,
                true
            ));
        }
    }

    let zellij = Some(MultiplexerKind::Zellij);
    assert!(terminal_protocol_allowed(
        zellij,
        TerminalProtocol::Sixel,
        false,
        false
    ));
    assert!(terminal_protocol_allowed(
        zellij,
        TerminalProtocol::KittyKeyboard,
        false,
        false
    ));
    for protocol in [
        TerminalProtocol::Queries,
        TerminalProtocol::SynchronizedOutput,
        TerminalProtocol::KittyGraphics,
        TerminalProtocol::Iterm2,
    ] {
        assert!(!terminal_protocol_allowed(zellij, protocol, false, false));
    }
}

#[test]
fn kitty_env_fallback_is_blocked_inside_multiplexer_unless_forced() {
    assert!(term_is_kitty_graphics_host_env(
        "xterm-kitty",
        "",
        None,
        false,
        false
    ));
    assert!(term_is_kitty_graphics_host_env(
        "xterm-256color",
        "wezterm",
        None,
        false,
        false
    ));
    assert!(!term_is_kitty_graphics_host_env(
        "xterm-kitty",
        "wezterm",
        Some(MultiplexerKind::Tmux),
        false,
        false
    ));
    assert!(term_is_kitty_graphics_host_env(
        "xterm-256color",
        "",
        Some(MultiplexerKind::Tmux),
        false,
        true
    ));
}

#[test]
fn iterm_env_fallback_is_blocked_inside_multiplexer_unless_forced() {
    assert!(term_is_iterm_host_env("iterm.app", None, false, false));
    assert!(term_is_iterm_host_env("wezterm", None, false, false));
    assert!(!term_is_iterm_host_env(
        "wezterm",
        Some(MultiplexerKind::Tmux),
        false,
        false
    ));
    assert!(term_is_iterm_host_env(
        "xterm",
        Some(MultiplexerKind::Tmux),
        false,
        true
    ));
}

#[test]
fn zellij_uses_protocol_specific_graphics_policy() {
    let zellij = Some(MultiplexerKind::Zellij);
    assert!(term_is_sixel_host_env(
        "xterm-256color",
        "wezterm",
        zellij,
        false,
        false
    ));
    assert!(!term_is_kitty_graphics_host_env(
        "xterm-kitty",
        "wezterm",
        zellij,
        false,
        false
    ));
    assert!(!term_is_iterm_host_env("iterm.app", zellij, false, false));
    assert!(kitty_keyboard_allowed_env(zellij, false, false));
    assert!(!synchronized_update_allowed(zellij, false, false, false));
    assert!(synchronized_update_allowed(zellij, true, false, false));

    for multiplexer in [MultiplexerKind::Tmux, MultiplexerKind::Screen] {
        assert!(!kitty_keyboard_allowed_env(Some(multiplexer), false, false));
        assert!(kitty_keyboard_allowed_env(Some(multiplexer), true, false));
        assert!(!synchronized_update_allowed(
            Some(multiplexer),
            false,
            false,
            false
        ));
    }
}

#[test]
fn graphics_support_blocks_kitty_without_ack_or_force() {
    let support = GraphicsEmissionSupport {
        real_terminal: true,
        capabilities: Capabilities::default(),
        force_kitty: false,
        force_sixel: false,
        force_iterm: false,
    };
    assert!(!support.should_emit_kitty());

    let acked = GraphicsEmissionSupport {
        capabilities: Capabilities {
            kitty_graphics: true,
            ..Default::default()
        },
        ..support
    };
    assert!(acked.should_emit_kitty());

    let forced = GraphicsEmissionSupport {
        force_kitty: true,
        ..support
    };
    assert!(forced.should_emit_kitty());

    let captured = GraphicsEmissionSupport {
        real_terminal: false,
        force_kitty: true,
        ..support
    };
    assert!(!captured.should_emit_kitty());
}

#[test]
fn graphics_support_blocks_sprixels_without_ack_or_force() {
    let support = GraphicsEmissionSupport {
        real_terminal: true,
        capabilities: Capabilities::default(),
        force_kitty: false,
        force_sixel: false,
        force_iterm: false,
    };
    assert!(!support.should_emit_sprixel(SprixelProtocol::Sixel));
    assert!(!support.should_emit_sprixel(SprixelProtocol::Iterm2));
    assert!(!support.should_emit_sprixel(SprixelProtocol::Unknown));

    let sixel_acked = GraphicsEmissionSupport {
        capabilities: Capabilities {
            sixel: true,
            ..Default::default()
        },
        ..support
    };
    assert!(sixel_acked.should_emit_sprixel(SprixelProtocol::Sixel));

    let iterm_forced = GraphicsEmissionSupport {
        force_iterm: true,
        ..support
    };
    assert!(iterm_forced.should_emit_sprixel(SprixelProtocol::Iterm2));
}

#[test]
fn sprixel_protocol_detects_sixel_and_iterm() {
    assert_eq!(
        sprixel_protocol("\x1bPqpayload\x1b\\"),
        SprixelProtocol::Sixel
    );
    assert_eq!(
        sprixel_protocol("\x1b]1337;File=inline=1:AAAA\x07"),
        SprixelProtocol::Iterm2
    );
    assert_eq!(sprixel_protocol("plain"), SprixelProtocol::Unknown);
}

#[test]
fn issue_448_kitty_keyboard_reply_parser() {
    assert_eq!(parse_kitty_keyboard_reply("\x1b[?0u"), Some(0));
    assert_eq!(parse_kitty_keyboard_reply("\x1b[?15u"), Some(15));
    // The reply arrives before the DA1 sentinel in the combined probe read.
    let combined = "\x1b[?1u\x1b[?62;22c\x1b[>1;4000;29c";
    assert_eq!(parse_kitty_keyboard_reply(combined), Some(1));
    let mut caps = Capabilities::default();
    parse_da1(combined, &mut caps);
    assert!(!caps.sixel, "a keyboard reply is not DA1 attribute 4");
    // `CSI ? 4 u` before a DA1 that does advertise sixel.
    let mut caps = Capabilities::default();
    parse_da1("\x1b[?4u\x1b[?62;4c", &mut caps);
    assert!(caps.sixel);
    // Malformed / unrelated input is rejected.
    for bad in [
        "",
        "\x1b[?u",
        "\x1b[?1",
        "\x1b[?1x",
        "\x1b[?a1u",
        "\x1b[1u",
        "\x1b[?62;4c",
        "\x1b[?2026;2$y",
    ] {
        assert_eq!(parse_kitty_keyboard_reply(bad), None, "{bad:?}");
    }
    // The demultiplexer keeps the reply out of the input stream.
    let (replies, input) = crate::event::reply::split(b"a\x1b[?7ub\x1b[?62c");
    assert_eq!(replies, b"\x1b[?7u\x1b[?62c");
    assert_eq!(input, b"ab");
}

#[test]
fn issue_448_kitty_keyboard_push_decision_matrix() {
    // (requested, policy, probe_answered, confirmed, forced) -> push
    let cases = [
        // Not requested: never push.
        ((false, true, true, true, true), false),
        // Policy denies (tmux/screen or disabled): never push.
        ((true, false, true, true, true), false),
        ((true, false, false, false, false), false),
        // The probe was answered and the terminal confirmed.
        ((true, true, true, true, false), true),
        // Answered without `CSI ? u` (DA1 only): no push unless forced.
        ((true, true, true, false, false), false),
        ((true, true, true, false, true), true),
        // No answer (zellij, Windows, unidentified PTY, native reader already
        // owning input, silent terminal): policy only.
        ((true, true, false, false, false), true),
    ];
    for ((requested, policy, probe_answered, confirmed, forced), expected) in cases {
        assert_eq!(
            kitty_keyboard_push_decision(requested, policy, probe_answered, confirmed, forced),
            expected,
            "{:?}",
            (requested, policy, probe_answered, confirmed, forced)
        );
    }
}

#[test]
fn issue_449_cpr_reply_is_demultiplexed_but_f3_is_not() {
    let (replies, input) = crate::event::reply::split(b"x\x1b[2;3Ry");
    assert_eq!(replies, b"\x1b[2;3R");
    assert_eq!(input, b"xy");
    // Legacy modified F3 (`CSI 1 ; 2 R`) stays input.
    let (replies, input) = crate::event::reply::split(b"\x1b[1;2R");
    assert!(replies.is_empty());
    assert_eq!(input, b"\x1b[1;2R");
}

// ---- Queries outside a session: raw mode and the capability cache ----

/// Stand-in for the terminal's raw-mode switch.
#[derive(Default)]
struct RawModeSwitch {
    enabled: std::cell::Cell<bool>,
    enables: std::cell::Cell<u32>,
    disables: std::cell::Cell<u32>,
    fail_enable: std::cell::Cell<bool>,
}

impl RawModeSwitch {
    fn acquire(&self, state: &mut QueryRawModeState) -> bool {
        state.acquire(
            || Ok(self.enabled.get()),
            || {
                if self.fail_enable.get() {
                    return Err(io::Error::other("not a terminal"));
                }
                self.enabled.set(true);
                self.enables.set(self.enables.get() + 1);
                Ok(())
            },
        )
    }

    fn release(&self, state: &mut QueryRawModeState) {
        state.release(|| {
            self.enabled.set(false);
            self.disables.set(self.disables.get() + 1);
        });
    }
}

#[test]
fn query_outside_a_session_borrows_raw_mode_and_returns_it() {
    let terminal = RawModeSwitch::default();
    let mut state = QueryRawModeState::new();

    // A probe holds raw mode across several queries; each query nests.
    assert!(terminal.acquire(&mut state));
    assert!(terminal.enabled.get(), "the reply is read in raw mode");
    assert!(terminal.acquire(&mut state));
    terminal.release(&mut state);
    assert!(
        terminal.enabled.get(),
        "an inner query must not end the outer borrow"
    );
    terminal.release(&mut state);
    assert!(!terminal.enabled.get(), "the previous mode is restored");
    assert_eq!((terminal.enables.get(), terminal.disables.get()), (1, 1));

    // The next query starts from scratch.
    assert!(terminal.acquire(&mut state));
    terminal.release(&mut state);
    assert_eq!((terminal.enables.get(), terminal.disables.get()), (2, 2));
}

#[test]
fn query_inside_a_session_leaves_raw_mode_alone() {
    let terminal = RawModeSwitch::default();
    terminal.enabled.set(true);
    let mut state = QueryRawModeState::new();

    assert!(terminal.acquire(&mut state));
    terminal.release(&mut state);
    assert!(terminal.enabled.get(), "the session still owns raw mode");
    assert_eq!((terminal.enables.get(), terminal.disables.get()), (0, 0));
}

#[test]
fn query_is_refused_when_raw_mode_cannot_be_enabled() {
    let terminal = RawModeSwitch::default();
    terminal.fail_enable.set(true);
    let mut state = QueryRawModeState::new();

    assert!(!terminal.acquire(&mut state));
    assert!(
        !state.acquire(|| Err(io::Error::other("no terminal")), || Ok(())),
        "an unknown mode is not a readable terminal"
    );
    // A refused query registered nothing, so a later one borrows normally
    // and nothing is disabled that was never enabled.
    terminal.fail_enable.set(false);
    assert!(terminal.acquire(&mut state));
    terminal.release(&mut state);
    assert_eq!((terminal.enables.get(), terminal.disables.get()), (1, 1));
}

/// A session that starts on one thread while a query on another thread is
/// borrowing raw mode must keep raw mode when the query finishes, and must
/// be the one to turn it off.
#[test]
fn session_started_during_a_query_takes_over_the_borrowed_raw_mode() {
    let terminal = RawModeSwitch::default();
    let mut state = QueryRawModeState::new();

    assert!(terminal.acquire(&mut state));
    let owned = state
        .enter_session(
            || Ok(terminal.enabled.get()),
            || unreachable!("raw mode is already on"),
        )
        .unwrap();
    assert!(owned, "the session ends what the query started");

    terminal.release(&mut state);
    assert!(
        terminal.enabled.get(),
        "the query must not switch raw mode off under the session"
    );
    assert_eq!(terminal.disables.get(), 0);

    // Without a query in flight the session decides from the terminal state.
    assert!(
        !state
            .enter_session(|| Ok(true), || unreachable!("already on"))
            .unwrap()
    );
    terminal.enabled.set(false);
    let enabled_by_session = std::cell::Cell::new(false);
    assert!(
        state
            .enter_session(
                || Ok(false),
                || {
                    enabled_by_session.set(true);
                    Ok(())
                }
            )
            .unwrap()
    );
    assert!(enabled_by_session.get());
    assert!(
        state
            .enter_session(|| Ok(false), || Err(io::Error::other("not a terminal")))
            .is_err()
    );
}

#[test]
fn capability_cache_keeps_only_a_settled_probe() {
    let confirmed = Capabilities {
        kitty_keyboard: true,
        sync_output: true,
        ..Capabilities::default()
    };
    let cache = CapabilityCache::new();
    assert_eq!(cache.get(), None);

    // The probe could not be sent: the fallback is reported, not remembered.
    let fallback = cache.resolve(|| CapabilityProbe {
        capabilities: Capabilities::default(),
        settled: false,
        kitty_keyboard_answered: false,
    });
    assert_eq!(fallback, Capabilities::default());
    assert_eq!(cache.get(), None, "an unsent probe must not stick");

    // The session-start probe then runs and its answer is kept.
    let probed = cache.resolve(|| CapabilityProbe {
        capabilities: confirmed,
        settled: true,
        kitty_keyboard_answered: true,
    });
    assert_eq!(probed, confirmed);
    assert_eq!(cache.get(), Some(confirmed));

    // Later calls never probe again.
    let cached = cache.resolve(|| unreachable!("the settled result is reused"));
    assert_eq!(cached, confirmed);
    assert!(cache.kitty_keyboard_answered());
}

/// #513: the Kitty keyboard push depends on whether the kept probe was
/// answered, not on whether queries are allowed when the session starts. A
/// probe that could not reach the terminal (the native reader already owned
/// input, so no query was sent) settles with defaults and no answer; the push
/// then follows policy instead of reading the default as "unsupported".
#[test]
fn issue_513_unanswered_probe_leaves_the_kitty_push_to_policy() {
    let cache = CapabilityCache::new();
    assert!(!cache.kitty_keyboard_answered());
    // An unsettled probe never sets the flag.
    let _ = cache.resolve(|| CapabilityProbe {
        capabilities: Capabilities::default(),
        settled: false,
        kitty_keyboard_answered: true,
    });
    assert!(!cache.kitty_keyboard_answered());

    let unanswered = cache.resolve(|| CapabilityProbe {
        capabilities: Capabilities::default(),
        settled: true,
        kitty_keyboard_answered: false,
    });
    assert!(!cache.kitty_keyboard_answered());
    assert!(kitty_keyboard_push_decision(
        true,
        true,
        cache.kitty_keyboard_answered(),
        unanswered.kitty_keyboard,
        false,
    ));

    // An answered probe without `CSI ? u` keeps the protocol off.
    let answered = CapabilityCache::new();
    let caps = answered.resolve(|| CapabilityProbe {
        capabilities: Capabilities::default(),
        settled: true,
        kitty_keyboard_answered: true,
    });
    assert!(!kitty_keyboard_push_decision(
        true,
        true,
        answered.kitty_keyboard_answered(),
        caps.kitty_keyboard,
        false,
    ));
}
