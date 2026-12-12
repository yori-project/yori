//! Forwards in the app: a server an agent starts in a pane on another
//! machine shows its port on the pane's bar, and one click opens it in the
//! person's browser here, through a forward this device's daemon holds;
//! the machine's card lists the forwards, opens one by number and stops
//! one; a link to the machine's loopback opens through a forward of its
//! port; and a forward outlives the app.

use crate::prelude::*;

/// The promise: a server's chip shows within a second of it listening.
const CHIP_SHOWS: Duration = Duration::from_secs(1);

/// The laptop and build, paired: Alice's app at the laptop is an owner
/// of build. Bob, an owner of build at its command line, runs a shell
/// there, `dev`, which Alice opens in her app.
async fn alice_opens_a_pane_on_build(w: &mut World) -> Result<(Machine, Machine, Person, Person, Terminal)> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    let dev = bob.start(&build, "dev", Program::Shell).await?;
    bob.attach(&dev).await?;
    titles_the_shell(&bob, &dev, "dev").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.opens_session(&dev).await?;
    Ok((laptop, build, alice, bob, dev))
}

/// `who` titles `t`'s shell `title`, as a shell set up for work is: a
/// clean shell's title is its whole command line, wider than any bar,
/// whose pieces (the port chips among them) drop before its title
/// shortens.
async fn titles_the_shell(who: &Person, t: &Terminal, title: &str) -> Result<()> {
    who.types(t, &format!("printf '\\033]0;{title}\\007'\n")).await?;
    who.sees_title(t, title).await
}

/// `3000 ↗`.
fn chip(port: u16) -> String {
    format!("{port} ↗")
}

/// The page the app opens for `port` here: `http://localhost:3000`.
fn here(port: u16) -> String {
    format!("http://localhost:{port}")
}

/// S-161: a server started in a pane shows its chip within a second; one click opens the page.
// The server an agent starts on build shows as `<port> ↗` on its pane's
// bar; a click forwards build's port here (at the same port, free here)
// and opens the page in her browser, which is shown build's page. Two
// more servers: the bar keeps the first chip and `+2`, whose menu opens
// either. On a pane of the laptop itself, the chip opens the page
// directly, with no forward.
#[scenario(id = "S-161", tags = ["app", "network"])]
async fn a_server_started_in_a_pane_shows_its_chip_and_one_click_opens_it(w: &mut World) -> Result<()> {
    let (laptop, build, alice, bob, dev) = alice_opens_a_pane_on_build(w).await?;
    let one = bob.starts_a_web_server_in(&build, &dev, "one").await?;
    alice.sees_port_chips(&dev, &[chip(one.port)], None).within_promise(CHIP_SHOWS, "a server's chip shows").await?;
    alice.clicks(&format!("Open port {} of build", one.port)).await?;
    alice.sees_links_opened(1, Some(&here(one.port))).await?;
    alice.is_shown_through_the_forward(&one.page_at("/")).await?;
    alice.sees_forwards_in_the_app(&[(&build, one.port, true)]).await?;

    // Past two ports, the first chip and the rest in its menu: one of
    // those not yet forwarded is picked there.
    let two = bob.starts_a_web_server_in(&build, &dev, "two").await?;
    let three = bob.starts_a_web_server_in(&build, &dev, "three").await?;
    let mut servers = [one.clone(), two, three];
    servers.sort_by_key(|s| s.port);
    alice.sees_port_chips(&dev, &[chip(servers[0].port)], Some("+2")).await?;
    let Some(picked) = servers[1..].iter().find(|s| s.port != one.port) else {
        anyhow::bail!("two ports in the menu, and one of them is not {}", one.port);
    };
    alice.clicks("More ports").await?;
    alice.clicks(&format!("Open port {} of build", picked.port)).await?;
    alice.sees_links_opened(2, Some(&here(picked.port))).await?;
    alice.is_shown_through_the_forward(&picked.page_at("/")).await?;
    alice.sees_forwards_in_the_app(&[(&build, one.port, true), (&build, picked.port, true)]).await?;

    // A pane of this machine itself: no forward.
    let lou = w.person("lou").owner_on(&laptop).await?;
    let mine = lou.start(&laptop, "mine", Program::Shell).await?;
    lou.attach(&mine).await?;
    titles_the_shell(&lou, &mine, "mine").await?;
    let local = lou.starts_a_web_server_in(&laptop, &mine, "local").await?;
    alice.opens_session(&mine).await?;
    alice.sees_port_chips(&mine, &[chip(local.port)], None).await?;
    alice.clicks(&format!("Open port {} of laptop", local.port)).await?;
    alice.sees_links_opened(3, Some(&here(local.port))).await?;
    alice.is_shown_from_this_machine(&local.page_at("/")).await?;
    alice.sees_forwards_in_the_app(&[(&build, one.port, true), (&build, picked.port, true)]).await?;
    Ok(())
}

/// S-162: open by number from the machine's card and Jump anywhere; stop ends its connections.
// On build's card in Settings → Machines, "Forward a port of build…"
// takes a number: a port nothing listens on is refused in build's own
// words; the server's port is forwarded, listed as listening, and its
// Open opens it. A connection the browser holds through it ends when
// Stop is clicked, and nothing listens here any more. Jump anywhere's
// `forward.open` and `forward.stop` do the same by name and number.
#[scenario(id = "S-162", tags = ["app", "network"])]
async fn a_port_forwarded_by_number_from_the_card_and_stopped(w: &mut World) -> Result<()> {
    let (_laptop, build, alice, bob, dev) = alice_opens_a_pane_on_build(w).await?;
    let server = bob.starts_a_web_server_in(&build, &dev, "api").await?;
    alice.does("settings.machines", &[]).await?;

    // Nothing listens at a port the system just gave back.
    let unused = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    alice.scrolls_to("Forward a port of build…").await?;
    alice.clicks("Forward a port of build…").await?;
    alice.types_in_the_field(&unused.to_string()).await?;
    alice.presses("Enter").await?;
    alice.sees_the_card_say_of_forwards(&build, &format!("nothing listens on build:{unused}"), true).await?;

    // The refused port stays in the field to fix (the model's
    // `the_card_takes_a_port_by_number_and_says_what_came_of_it` proves it
    // is kept): here Escape puts the field back, and the server's port is
    // typed afresh.
    alice.presses("Escape").await?;
    alice.scrolls_to("Forward a port of build…").await?;
    alice.clicks("Forward a port of build…").await?;
    alice.types_in_the_field(&server.port.to_string()).await?;
    alice.presses("Enter").await?;
    let local = alice.sees_forwards_in_the_app(&[(&build, server.port, true)]).await?[0];
    alice.scrolls_to(&format!("Open build:{}", server.port)).await?;
    alice.clicks(&format!("Open build:{}", server.port)).await?;
    alice.sees_links_opened(1, Some(&here(local))).await?;
    alice.is_shown_through_the_forward(&server.page_at("/")).await?;

    let held = alice.holds_a_connection_at(local).await?;
    alice.scrolls_to(&format!("Stop forwarding build:{}", server.port)).await?;
    alice.clicks(&format!("Stop forwarding build:{}", server.port)).await?;
    alice.sees_forwards_in_the_app(&[]).await?;
    alice.sees_the_held_connection_end(held).await?;
    alice.finds_nothing_listening_here_at(local).await?;

    // By name and number, from Jump anywhere's commands.
    let port = server.port.to_string();
    alice.does("forward.open", &["build", &port]).await?;
    alice.sees_forwards_in_the_app(&[(&build, server.port, true)]).await?;
    alice.does("forward.stop", &["build", &port]).await?;
    alice.sees_forwards_in_the_app(&[]).await?;
    Ok(())
}

/// S-163: ⌘-click on a link to the machine's loopback in its pane opens the machine's page.
// Build's server prints a link to itself (OSC 8) at `localhost`, with a
// path, a query and a fragment. Another program here holds its port, so
// the forward listens at another: the link key's click opens the link at
// that port, the rest kept, and her browser is shown build's page at that
// path (a browser keeps the fragment to itself). The chip says where. Copy link copies it as written.
#[scenario(id = "S-163", tags = ["app", "network"])]
async fn a_link_to_the_machines_loopback_opens_through_a_forward(w: &mut World) -> Result<()> {
    let (_laptop, build, alice, bob, dev) = alice_opens_a_pane_on_build(w).await?;
    let server = bob.starts_a_web_server_in(&build, &dev, "docs").await?;
    // On Linux a run's forwards listen at an address of their own, where
    // the port is free: another program holds it there. Elsewhere the
    // server itself holds it here.
    let _held = linux_holds_the_port_where_forwards_listen(server.port)?;
    let link = format!("http://localhost:{}/guide/start?lang=en#top", server.port);
    bob.types(&dev, &format!("clear; printf 'read {}\\n'\n", osc8(&link, "the-guide"))).await?;
    alice.sees(&dev, "read the-guide").await?;

    alice.holds_the_link_key(true).await?;
    alice.clicks_on(&dev, "the-guide").await?;
    alice.holds_the_link_key(false).await?;
    let local = alice.sees_forwards_in_the_app(&[(&build, server.port, true)]).await?[0];
    anyhow::ensure!(local != server.port, "the forward listens at {local}, the port another program holds");
    let opened = format!("http://localhost:{local}/guide/start?lang=en#top");
    alice.sees_links_opened(1, Some(&opened)).await?;
    alice.is_shown_through_the_forward(&server.page_at("/guide/start?lang=en")).await?;
    alice.sees_port_chips(&dev, &[format!("{} → {local} ↗", server.port)], None).await?;

    alice.right_clicks_on(&dev, "the-guide").await?;
    alice.picks_from_the_pane_menu("Copy link").await?;
    alice.sees_link_copied(&link).await?;
    Ok(())
}

/// S-164: a forward opened in the app still serves its page after Reopen Yori.
// The forward is this device's daemon's: with the app quit, the page is
// still served; opened again, the app lists the forward and the chip, and
// the page is served still.
#[scenario(id = "S-164", tags = ["app", "network", "restart"])]
async fn a_forward_opened_in_the_app_outlives_it(w: &mut World) -> Result<()> {
    let (_laptop, build, alice, bob, dev) = alice_opens_a_pane_on_build(w).await?;
    let server = bob.starts_a_web_server_in(&build, &dev, "web").await?;
    alice.sees_port_chips(&dev, &[chip(server.port)], None).await?;
    alice.clicks(&format!("Open port {} of build", server.port)).await?;
    alice.sees_links_opened(1, Some(&here(server.port))).await?;
    let local = alice.sees_forwards_in_the_app(&[(&build, server.port, true)]).await?[0];

    alice.quits_app().await?;
    alice.is_shown_at(local, &server.page_at("/")).await?;
    alice.opens_app().await?;
    alice.sees_forwards_in_the_app(&[(&build, server.port, true)]).await?;
    alice.opens_session(&dev).await?;
    alice.sees_port_chips(&dev, &[chip(server.port)], None).await?;
    alice.clicks(&format!("Open port {} of build", server.port)).await?;
    alice.sees_links_opened(1, Some(&here(local))).await?;
    alice.is_shown_through_the_forward(&server.page_at("/")).await?;
    alice.sees_forwards_in_the_app(&[(&build, server.port, true)]).await?;
    Ok(())
}

/// On Linux, a listener at `port` where a run's forwards listen, held
/// until dropped; elsewhere none (the server's own holds it there).
fn linux_holds_the_port_where_forwards_listen(port: u16) -> Result<Option<std::net::TcpListener>> {
    if !cfg!(target_os = "linux") {
        return Ok(None);
    }
    Ok(Some(std::net::TcpListener::bind((yori_scenario::forwards_listen_at(), port))?))
}

/// `text` as a link to `target` (OSC 8), as `printf` writes it from
/// inside single quotes.
fn osc8(target: &str, text: &str) -> String {
    format!("\\033]8;;{target}\\033\\\\{text}\\033]8;;\\033\\\\")
}
