// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    policy_test_support::source_inventory::{
        SourceIdentity, SourceInventory, cfg_attribute_requires_test, walk_member,
    },
    release_rail_tests::workspace_root,
};
use std::collections::BTreeSet;
use std::path::Path;
use syn::{
    Expr, ExprMethodCall, ExprPath, FnArg, ImplItemFn, Item, ItemFn, ItemImpl, ItemMod, Pat, Stmt,
    Type, UseTree,
    visit::{self, Visit},
};

const SYNC_NOTIFY_METHODS: &[&str] = &[
    "show",
    "show_debug",
    "wait_for_action",
    "wait_for_response",
    "close",
    "on_close",
    "update",
];

const SYNC_NOTIFY_FREE_FNS: &[&str] = &[
    "get_capabilities",
    "get_server_information",
    "handle_action",
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct BlockingFinding {
    file: String,
    rule: &'static str,
    detail: String,
}

#[derive(Default)]
struct BlockingVisitor<'a> {
    file: &'a str,
    in_test_only: bool,
    notify_rust_imported: bool,
    notify_bindings: BTreeSet<String>,
    findings: Vec<BlockingFinding>,
}

impl<'a> BlockingVisitor<'a> {
    fn check_use_tree(&mut self, tree: &UseTree, prefix: &mut Vec<String>) {
        match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.check_prefix(prefix);
                self.check_use_tree(&path.tree, prefix);
                prefix.pop();
            }
            UseTree::Name(name) => {
                prefix.push(name.ident.to_string());
                self.check_prefix(prefix);
                prefix.pop();
            }
            UseTree::Rename(rename) => {
                prefix.push(rename.ident.to_string());
                self.check_prefix(prefix);
                prefix.pop();
            }
            UseTree::Glob(_) => {
                self.check_prefix(prefix);
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.check_use_tree(item, prefix);
                }
            }
        }
    }

    fn check_prefix(&mut self, segments: &[String]) {
        if segments.iter().any(|s| s == "notify_rust") {
            self.notify_rust_imported = true;
        }
        for pair in segments.windows(2) {
            if pair[0] == "zbus" {
                if pair[1] == "blocking" {
                    self.findings.push(BlockingFinding {
                        file: self.file.to_owned(),
                        rule: "zbus-blocking",
                        detail: segments.join("::"),
                    });
                } else if pair[1] == "block_on" {
                    self.findings.push(BlockingFinding {
                        file: self.file.to_owned(),
                        rule: "zbus-block-on",
                        detail: segments.join("::"),
                    });
                }
            }
            if pair[0] == "notify_rust" && SYNC_NOTIFY_FREE_FNS.contains(&pair[1].as_str()) {
                self.findings.push(BlockingFinding {
                    file: self.file.to_owned(),
                    rule: "notify-rust-sync",
                    detail: segments.join("::"),
                });
            }
        }
        if self.notify_rust_imported
            && segments.len() == 1
            && SYNC_NOTIFY_FREE_FNS.contains(&segments[0].as_str())
        {
            self.findings.push(BlockingFinding {
                file: self.file.to_owned(),
                rule: "notify-rust-sync",
                detail: segments[0].clone(),
            });
        }
    }

    fn path_segments(path: &syn::Path) -> Vec<String> {
        path.segments.iter().map(|s| s.ident.to_string()).collect()
    }

    fn type_mentions_notify_rust(&self, ty: &Type) -> bool {
        match ty {
            Type::Path(tp) => {
                let segs = Self::path_segments(&tp.path);
                let direct = segs.iter().any(|s| s == "notify_rust")
                    || (self.notify_rust_imported
                        && segs
                            .iter()
                            .any(|s| s == "Notification" || s == "NotificationHandle"));
                direct
                    || tp.path.segments.iter().any(|seg| match &seg.arguments {
                        syn::PathArguments::AngleBracketed(args) => args.args.iter().any(|arg| {
                            matches!(arg, syn::GenericArgument::Type(t) if self.type_mentions_notify_rust(t))
                        }),
                        _ => false,
                    })
            }
            Type::Reference(r) => self.type_mentions_notify_rust(&r.elem),
            Type::Paren(p) => self.type_mentions_notify_rust(&p.elem),
            Type::Group(g) => self.type_mentions_notify_rust(&g.elem),
            _ => false,
        }
    }

    fn expr_mentions_notify_rust(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Path(p) => {
                let segs = Self::path_segments(&p.path);
                segs.iter().any(|s| s == "notify_rust")
                    || (self.notify_rust_imported
                        && segs
                            .iter()
                            .any(|s| s == "Notification" || s == "NotificationHandle"))
                    || (segs.len() == 1 && self.notify_bindings.contains(&segs[0]))
            }
            Expr::Call(c) => self.expr_mentions_notify_rust(&c.func),
            Expr::MethodCall(m) => {
                m.method == "show_async" || self.expr_mentions_notify_rust(&m.receiver)
            }
            Expr::Await(a) => self.expr_mentions_notify_rust(&a.base),
            Expr::Reference(r) => self.expr_mentions_notify_rust(&r.expr),
            Expr::Paren(p) => self.expr_mentions_notify_rust(&p.expr),
            Expr::Group(g) => self.expr_mentions_notify_rust(&g.expr),
            Expr::Try(t) => self.expr_mentions_notify_rust(&t.expr),
            Expr::Match(m) => {
                self.expr_mentions_notify_rust(&m.expr)
                    || m.arms
                        .iter()
                        .any(|arm| self.expr_mentions_notify_rust(&arm.body))
            }
            Expr::If(e) => {
                self.expr_mentions_notify_rust(&e.cond)
                    || self.block_mentions_notify_rust(&e.then_branch)
                    || e.else_branch
                        .as_ref()
                        .is_some_and(|(_, else_expr)| self.expr_mentions_notify_rust(else_expr))
            }
            Expr::Let(l) => self.expr_mentions_notify_rust(&l.expr),
            Expr::Block(b) => self.block_mentions_notify_rust(&b.block),
            Expr::Async(a) => self.block_mentions_notify_rust(&a.block),
            _ => false,
        }
    }

    fn block_mentions_notify_rust(&self, block: &syn::Block) -> bool {
        block.stmts.iter().any(|stmt| match stmt {
            Stmt::Expr(expr, _) => self.expr_mentions_notify_rust(expr),
            Stmt::Local(local) => local
                .init
                .as_ref()
                .is_some_and(|init| self.expr_mentions_notify_rust(&init.expr)),
            _ => false,
        })
    }

    fn collect_pat_idents(pat: &Pat, out: &mut Vec<String>) {
        match pat {
            Pat::Ident(ident) => out.push(ident.ident.to_string()),
            Pat::Type(pat_type) => Self::collect_pat_idents(&pat_type.pat, out),
            Pat::Reference(r) => Self::collect_pat_idents(&r.pat, out),
            _ => {}
        }
    }

    fn record_fn_args(&mut self, inputs: &syn::punctuated::Punctuated<FnArg, syn::Token![,]>) {
        for arg in inputs {
            if let FnArg::Typed(pat_type) = arg
                && self.type_mentions_notify_rust(&pat_type.ty)
            {
                let mut names = Vec::new();
                Self::collect_pat_idents(&pat_type.pat, &mut names);
                self.notify_bindings.extend(names);
            }
        }
    }
}

impl<'ast> Visit<'ast> for BlockingVisitor<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let attrs = match item {
            Item::Const(i) => &i.attrs,
            Item::Enum(i) => &i.attrs,
            Item::ExternCrate(i) => &i.attrs,
            Item::Fn(i) => &i.attrs,
            Item::ForeignMod(i) => &i.attrs,
            Item::Impl(i) => &i.attrs,
            Item::Macro(i) => &i.attrs,
            Item::Mod(i) => &i.attrs,
            Item::Static(i) => &i.attrs,
            Item::Struct(i) => &i.attrs,
            Item::Trait(i) => &i.attrs,
            Item::TraitAlias(i) => &i.attrs,
            Item::Type(i) => &i.attrs,
            Item::Union(i) => &i.attrs,
            Item::Use(i) => &i.attrs,
            _ => return,
        };
        let prev = self.in_test_only;
        if attrs.iter().any(cfg_attribute_requires_test) {
            self.in_test_only = true;
        }
        if !self.in_test_only {
            visit::visit_item(self, item);
        }
        self.in_test_only = prev;
    }

    fn visit_item_fn(&mut self, func: &'ast ItemFn) {
        if self.in_test_only || func.attrs.iter().any(cfg_attribute_requires_test) {
            return;
        }
        let saved = self.notify_bindings.clone();
        self.record_fn_args(&func.sig.inputs);
        visit::visit_item_fn(self, func);
        self.notify_bindings = saved;
    }

    fn visit_impl_item_fn(&mut self, func: &'ast ImplItemFn) {
        if self.in_test_only || func.attrs.iter().any(cfg_attribute_requires_test) {
            return;
        }
        let saved = self.notify_bindings.clone();
        self.record_fn_args(&func.sig.inputs);
        visit::visit_impl_item_fn(self, func);
        self.notify_bindings = saved;
    }

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if self.in_test_only || module.attrs.iter().any(cfg_attribute_requires_test) {
            return;
        }
        visit::visit_item_mod(self, module);
    }

    fn visit_item_impl(&mut self, item_impl: &'ast ItemImpl) {
        if self.in_test_only || item_impl.attrs.iter().any(cfg_attribute_requires_test) {
            return;
        }
        visit::visit_item_impl(self, item_impl);
    }

    fn visit_item_use(&mut self, item_use: &'ast syn::ItemUse) {
        if self.in_test_only {
            return;
        }
        let mut prefix = Vec::new();
        self.check_use_tree(&item_use.tree, &mut prefix);
    }

    fn visit_expr_path(&mut self, expr_path: &'ast ExprPath) {
        if self.in_test_only {
            return;
        }
        let segs = Self::path_segments(&expr_path.path);
        self.check_prefix(&segs);
        visit::visit_expr_path(self, expr_path);
    }

    fn visit_type_path(&mut self, type_path: &'ast syn::TypePath) {
        if self.in_test_only {
            return;
        }
        let segs = Self::path_segments(&type_path.path);
        self.check_prefix(&segs);
        visit::visit_type_path(self, type_path);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        if self.in_test_only {
            return;
        }
        visit::visit_local(self, local);
        if let Some(init) = &local.init
            && self.expr_mentions_notify_rust(&init.expr)
        {
            let mut names = Vec::new();
            Self::collect_pat_idents(&local.pat, &mut names);
            self.notify_bindings.extend(names);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if self.in_test_only {
            return;
        }
        let method = call.method.to_string();
        if SYNC_NOTIFY_METHODS.contains(&method.as_str()) {
            let receiver_is_notification = self.expr_mentions_notify_rust(&call.receiver)
                || match &*call.receiver {
                    Expr::Path(p) => {
                        let name = p
                            .path
                            .segments
                            .last()
                            .map(|s| s.ident.to_string())
                            .unwrap_or_default();
                        self.notify_rust_imported
                            && (name.contains("notification") || name.contains("notif"))
                    }
                    _ => false,
                };
            if receiver_is_notification {
                self.findings.push(BlockingFinding {
                    file: self.file.to_owned(),
                    rule: "notify-rust-sync",
                    detail: format!(".{method}()"),
                });
            }
        }
        visit::visit_expr_method_call(self, call);
    }
}

fn scan_syntax(file: &str, syntax: &syn::File) -> Vec<BlockingFinding> {
    let mut visitor = BlockingVisitor {
        file,
        ..BlockingVisitor::default()
    };
    visitor.visit_file(syntax);
    visitor.findings
}

fn scan_solstone_linux_src(root: &Path) -> (usize, Vec<BlockingFinding>) {
    let mut inventory = SourceInventory::default();
    let crate_root = root.join("crates/solstone-linux");
    walk_member(
        root,
        &crate_root.join("src/lib.rs"),
        SourceIdentity {
            package: "solstone-linux".into(),
            target: "solstone-linux".into(),
            target_kind: "lib".into(),
            module: Vec::new(),
            item: None,
            cfg_context: Vec::new(),
            test_only: false,
        },
        &mut inventory,
    )
    .expect("walk solstone-linux lib sources");
    walk_member(
        root,
        &crate_root.join("src/main.rs"),
        SourceIdentity {
            package: "solstone-linux".into(),
            target: "solstone-linux".into(),
            target_kind: "bin".into(),
            module: Vec::new(),
            item: None,
            cfg_context: Vec::new(),
            test_only: false,
        },
        &mut inventory,
    )
    .expect("walk solstone-linux bin sources");

    let mut inspected = 0_usize;
    let mut findings = Vec::new();
    for node in &inventory.nodes {
        if node.identity.test_only {
            continue;
        }
        inspected += 1;
        let label = node.path.display().to_string();
        findings.extend(scan_syntax(&label, &node.syntax));
    }
    (inspected, findings)
}

#[test]
fn production_sources_forbid_zbus_blocking_and_sync_notify_rust() {
    let root = workspace_root();
    let (inspected, findings) = scan_solstone_linux_src(&root);
    assert!(
        inspected >= 30,
        "expected to scan solstone-linux production modules, only saw {inspected}"
    );
    assert!(
        findings.is_empty(),
        "blocking zbus or synchronous notify_rust calls found in production sources: {findings:#?}"
    );
}

#[test]
fn blocking_dbus_policy_negative_controls_catch_each_forbidden_form() {
    let cases = [
        (
            "zbus-blocking-path",
            "fn f() { let _ = zbus::blocking::Connection::session(); }",
            "zbus-blocking",
        ),
        (
            "zbus-blocking-use",
            "use zbus::blocking::Proxy; fn f() {}",
            "zbus-blocking",
        ),
        (
            "ashpd-reexport-zbus-blocking",
            "fn f() { let _ = ashpd::zbus::blocking::Connection::session(); }",
            "zbus-blocking",
        ),
        (
            "ashpd-reexport-zbus-block-on",
            "fn f() { let _ = ashpd::zbus::block_on(async {}); }",
            "zbus-block-on",
        ),
        (
            "zbus-block-on",
            "fn f() { let _ = zbus::block_on(async {}); }",
            "zbus-block-on",
        ),
        (
            "notify-rust-sync-chain",
            "fn f() { let _ = notify_rust::Notification::new().summary(\"a\").show(); }",
            "notify-rust-sync",
        ),
        (
            "notify-rust-sync-show-debug",
            "fn f() { let _ = notify_rust::Notification::new().show_debug(); }",
            "notify-rust-sync",
        ),
        (
            "notify-rust-sync-var",
            "use notify_rust::Notification; fn f() { let mut n = Notification::new(); let _ = n.show(); }",
            "notify-rust-sync",
        ),
        (
            "notify-rust-sync-fn-arg",
            "fn f(msg: notify_rust::Notification) { let _ = msg.show(); }",
            "notify-rust-sync",
        ),
        (
            "notify-rust-sync-handle",
            "async fn f() { let h = notify_rust::Notification::new().show_async().await.unwrap(); h.wait_for_action(|_| {}); }",
            "notify-rust-sync",
        ),
        (
            "notify-rust-sync-match-handle",
            "async fn f() { let h = match notify_rust::Notification::new().show_async().await { Ok(h) => h, Err(_) => return }; h.wait_for_action(|_| {}); }",
            "notify-rust-sync",
        ),
        (
            "notify-rust-sync-free-fn",
            "fn f() { let _ = notify_rust::get_capabilities(); }",
            "notify-rust-sync",
        ),
    ];

    for (name, src, expected_rule) in cases {
        let syntax = syn::parse_file(src).expect("parse negative control");
        let findings = scan_syntax(name, &syntax);
        assert!(
            findings.iter().any(|f| f.rule == expected_rule),
            "case {name} did not report {expected_rule}: {findings:#?}"
        );
    }

    // Async forms and #[cfg(test)] items are allowed.
    let ok_src = r#"
        async fn prod() {
            let h = match notify_rust::Notification::new().summary("ok").show_async().await {
                Ok(h) => h,
                Err(_) => return,
            };
            h.wait_for_action_async(|_| {}).await;
        }
        #[cfg(test)]
        mod tests {
            fn t() {
                let _ = zbus::blocking::Connection::session();
                let _ = zbus::block_on(async {});
                let _ = notify_rust::Notification::new().show();
            }
        }
    "#;
    let syntax = syn::parse_file(ok_src).expect("parse positive control");
    assert!(scan_syntax("ok", &syntax).is_empty());
}
