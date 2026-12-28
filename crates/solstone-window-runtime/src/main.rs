// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_window_runtime::admission::Service;
use std::io;

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    let (action, args) = args.split_first().ok_or_else(invalid)?;
    match action.as_str() {
        "verify" => Service::parse(args)?.verify(),
        "activate" => Service::parse(args)?.activate(),
        "activate255" => Service::parse(args)?.activate_255(),
        "host" | "host255" => {
            let (display, registration) = args.split_first().ok_or_else(invalid)?;
            Service::parse(registration)?
                .host(display.parse().map_err(|_| invalid())?, action == "host255")
        }
        _ => Err(invalid()),
    }
}
