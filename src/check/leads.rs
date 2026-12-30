//! Values of the program that lead to another one by a function `deref`: where a function, a
//! field or an element is not there for the value itself, it is that of what the value leads to,
//! as in Rust, and the fix says so: `names.deref().len()`, `names.deref_mut().push(x)`.

use crate::ast::{Kind, Node};
use crate::defs::LIBRARY;
use crate::types::{Ty, BUILTIN_TYPES};

use super::context::Cx;
use super::places::Looked;
use super::Checker;

/// Functions that a value of any type has for itself, by a trait that Rust programs derive.
const FOR_EVERY: [&str; 18] = [
    "deref",
    "deref_mut",
    "clone",
    "into",
    "try_into",
    "cmp",
    "partial_cmp",
    "eq",
    "ne",
    "max",
    "min",
    "clamp",
    "hash",
    "borrow",
    "borrow_mut",
    "to_owned",
    "feed_hash",
    "into_iter",
];

impl Checker<'_> {
    /// What a value of this type leads to by a function of the program.
    fn lead_of(&self, ty: Ty) -> Option<Ty> {
        let Ty::Named(name, args) = ty.target() else {
            return None;
        };
        if BUILTIN_TYPES.contains(&name) {
            return None;
        }
        let sig = self
            .sigs
            .function(&self.sigs.own_name(ty.target(), "deref")?)?;
        let gives = sig.ret.target();
        (sig.params.len() == 1).then(|| gives.subst(&sig.generics, args))
    }

    /// Whether it is a call of a `deref` of the program, whose place is only looked at.
    pub(super) fn is_lead(&self, n: &Node) -> bool {
        !self.sigs.leads.is_empty()
            && n.kind == Kind::Call
            && matches!(n.target.get(), Some(Ty::Named(full, _)) if self.sigs.leads.contains(full))
    }

    /// Whether the current function is a `deref`, which gives a place in what is lent to it.
    pub(super) fn is_in_lead(cx: &Cx<'_>) -> bool {
        let gives_place = |ret: &Node| matches!(ret.ty.get(), Some(Ty::Ref(_, true)));
        crate::defs::last_part(&cx.f.val) == "deref"
            && cx.f.kind == Kind::Fn
            && gives_place(&cx.f.kids[1])
    }

    /// `x.deref()`, or `x.deref_mut()` where what it leads to changes.
    fn led(&self, x: &Node, ty: Ty, changes: bool) -> Node {
        let can_change = changes && self.sigs.has_own(ty.target(), "deref_mut");
        let function = if can_change { ".deref_mut" } else { ".deref" };
        let x = match x.kind {
            Kind::Ref => x.kids[0].clone(),
            _ => x.clone(),
        };
        Node::new(Kind::Call, function, vec![x])
    }

    fn say_led(&mut self, n: &Node, better: &Node, ty: Ty, to: Ty, cx: &mut Cx<'_>) {
        let msg = format!(
            "this is of the `{}` that a `{}` leads to by its `deref`",
            to.name(),
            ty.target().name()
        );
        let fix = self.swap(cx, n, better, "write the `deref` down".to_string());
        self.error(cx, "E0201", n, msg, Some(fix));
    }

    /// Whether a call after a dot is one of a function of what the value leads to. That is
    /// reported, with the call as it is meant.
    pub(super) fn led_on<'a>(&mut self, n: &'a Node, name: &str, cx: &mut Cx<'a>) -> bool {
        if FOR_EVERY.contains(&name) || n.kids.is_empty() {
            return false;
        }
        let Some(mut ty) = self.operand_ahead(n, 0, cx) else {
            return false;
        };
        while let Some((inner, _)) = ty.behind() {
            ty = cx.resolve(inner);
        }
        let Some(to) = self.lead_of(ty) else {
            return false;
        };
        let has_own = self.sigs.has_own(ty.target(), name)
            || self.function_by_trait(ty, name, cx).is_some()
            || self.sigs.every.contains_key(name);
        if has_own {
            return false;
        }
        let changes = match (to, self.sigs.has_own(to, name)) {
            (Ty::Named(..), true) => {
                let full = self.sigs.own_name(to, name);
                let sig = full.and_then(|full| self.sigs.function(&full));
                let first = sig.and_then(|s| s.params.first());
                matches!(first, Some(Ty::Ref(_, true)))
            }
            _ => self.changes_receiver(name, n.kids.len(), Some(to)),
        };
        let mut better = n.clone();
        better.kids[0] = self.led(&n.kids[0], ty, changes);
        self.say_led(n, &better, ty, to, cx);
        true
    }

    /// Whether `*x` is what `x` leads to, which is reported, and not the value itself that `x`
    /// is a borrow of.
    pub(super) fn starred_lead(&mut self, n: &Node, looked: &Looked, cx: &mut Cx<'_>) -> bool {
        let ty = cx.resolve(looked.ty);
        let Some(to) = self.lead_of(ty) else {
            return false;
        };
        let x = &n.kids[0];
        let is_value = match x.kind {
            Kind::Var if !x.val.contains('.') => {
                let Some(var) = cx.lookup(&x.val).map(|v| &cx.vars[v]) else {
                    return false;
                };
                let params = cx.f.kids.first().filter(|p| p.kind == Kind::Params);
                let is_param = params.is_some_and(|p| p.kids.iter().any(|p| p.val == x.val));
                match (var.ty.map(|t| cx.resolve(t)), var.decl) {
                    (Some(Ty::Ref(..)), _) => Some(false),
                    (_, Some(decl)) if matches!(decl.kind, Kind::Let | Kind::LetMut) => {
                        let init = decl.kids.get(1);
                        Some(!init.is_some_and(|i| i.kind == Kind::Ref))
                    }
                    _ if is_param => Some(true),
                    _ => None,
                }
            }
            // The star inside took the borrow away.
            Kind::Unary => Some(true),
            // What the library gives of a list is lent or not, as its elements are.
            Kind::Call => match x.target.get() {
                Some(Ty::Named(full, _)) if full.split("::").next() != Some(LIBRARY) => Some(true),
                _ => None,
            },
            Kind::Var | Kind::Field | Kind::StructLit => Some(true),
            _ => None,
        };
        let text = crate::printer::print_snippet(x);
        match is_value {
            Some(false) => false,
            Some(true) => {
                let better = self.led(x, ty, self.is_changed_here(n, cx));
                self.say_led(n, &better, ty, to, cx);
                true
            }
            None => {
                let name = ty.target().name();
                let msg = format!(
                    "whether `{0}` is a `{name}` or a borrow of one is not plain here, and `*{0}` means something else for each; write `{0}.deref()` for the `{1}` that it leads to, and `{0}` for the `{name}` itself",
                    text,
                    to.name()
                );
                self.error(cx, "E0201", n, msg, None);
                true
            }
        }
    }

    /// `pooled.strokes` for a field of what the value leads to. `at` is the place of the field
    /// in the path that `n` has.
    pub(super) fn led_field(&mut self, n: &Node, ty: Ty, at: usize, cx: &mut Cx<'_>) -> bool {
        if self.sigs.leads.is_empty() {
            return false;
        }
        let Some(to) = self.lead_of(ty) else {
            return false;
        };
        // In a variable the path starts with its name.
        let is_path = matches!(n.kind, Kind::Var | Kind::Assign);
        let parts: Vec<&str> = n.val.split('.').collect();
        let at = at + usize::from(is_path);
        let (before, after) = (parts[..at].join("."), parts[at..].join("."));
        let base = match (is_path, before.is_empty()) {
            (true, _) => Node::new(Kind::Var, before, vec![]),
            (false, true) => n.kids[0].clone(),
            (false, false) => Node::new(Kind::Field, before, vec![n.kids[0].clone()]),
        };
        let is_assigned = n.kind == Kind::Assign;
        let changes = is_assigned || self.is_changed_here(n, cx);
        let place = Node::new(Kind::Field, after, vec![self.led(&base, ty, changes)]);
        let better = match n.kids.first().filter(|_| is_assigned) {
            // `p.id += 1` asks for the place once.
            Some(value)
                if value.kind == Kind::Binary
                    && value.kids[0].kind == Kind::Var
                    && value.kids[0].val == n.val =>
            {
                Node::new(
                    Kind::AssignIndex,
                    value.val.clone(),
                    vec![place, value.kids[1].clone()],
                )
            }
            Some(value) => Node::new(Kind::AssignIndex, "", vec![place, value.clone()]),
            None => place,
        };
        self.say_led(n, &better, ty, to, cx);
        true
    }

    /// `names[0]` for an element of what the value leads to.
    pub(super) fn led_element(&mut self, n: &Node, ty: Ty, cx: &mut Cx<'_>) -> bool {
        let Some(to) = self.lead_of(ty).filter(|_| !self.sigs.leads.is_empty()) else {
            return false;
        };
        let mut better = n.clone();
        better.kids[0] = self.led(&n.kids[0], ty, self.is_changed_here(n, cx));
        self.say_led(n, &better, ty, to, cx);
        true
    }

    /// `match *found { .. }` for what the value leads to.
    pub(super) fn led_match(&mut self, n: &Node, ty: Ty, cx: &mut Cx<'_>) -> bool {
        let Some(to) = self.lead_of(ty).filter(|_| !self.sigs.leads.is_empty()) else {
            return false;
        };
        let value = &n.kids[0];
        let better = self.led(value, ty, value.kind == Kind::Ref && value.val == "&mut");
        cx.path.push((n.kind, 0));
        self.say_led(value, &better, ty, to, cx);
        cx.path.pop();
        true
    }

    /// `let text: &str = &name;`: another name for what the value leads to.
    pub(super) fn led_let<'a>(&mut self, s: &'a Node, want: Ty, cx: &mut Cx<'a>) -> bool {
        if self.sigs.leads.is_empty() {
            return false;
        }
        let Some(got) = self.operand_ahead(s, 1, cx) else {
            return false;
        };
        let Some(led) = self.led_to(&s.kids[1], got, want, true, cx) else {
            return false;
        };
        let mut better = s.clone();
        better.kids = vec![
            Node::new(Kind::Type, "_", vec![]),
            led.kids
                .into_iter()
                .next()
                .unwrap_or_else(|| s.kids[1].clone()),
        ];
        better.comments.clear();
        self.say_led(s, &better, got, want.target(), cx);
        true
    }

    /// `for name in names.iter()` for what the value leads to.
    pub(super) fn led_loop(&mut self, s: &Node, ty: Ty, cx: &mut Cx<'_>) -> bool {
        let Some(to) = self.lead_of(ty).filter(|_| !self.sigs.leads.is_empty()) else {
            return false;
        };
        let items = &s.kids[0];
        let changes = items.kind == Kind::Ref && items.val == "&mut";
        let led = self.led(items, ty, changes);
        let better = match changes {
            true => Node::new(Kind::Ref, "&mut", vec![led]),
            false => led,
        };
        cx.path.push((Kind::ForEach, 0));
        self.say_led(items, &better, ty, to, cx);
        cx.path.pop();
        true
    }

    /// `&names` where a borrow of what it leads to is called for.
    pub(super) fn led_to(
        &self,
        a: &Node,
        got: Ty,
        want: Ty,
        is_lent: bool,
        cx: &Cx<'_>,
    ) -> Option<Node> {
        if self.sigs.leads.is_empty() {
            return None;
        }
        let (target, mutable) = match want {
            Ty::Ref(t, mutable) => (*t, mutable),
            Ty::Slice(e, mutable) => (Ty::Vec(e), mutable),
            _ => return None,
        };
        // `&mut *x`, where the star took a borrow away.
        let is_lent = is_lent || a.kind == Kind::Ref || matches!(a.ty.get(), Some(Ty::Ref(..)));
        let of_param = |a: &Node| {
            let var = cx.lookup(&a.val).filter(|_| a.kind == Kind::Var)?;
            matches!(cx.vars[var].ty, Some(Ty::Ref(..))).then_some(())
        };
        if !is_lent && of_param(a).is_none() {
            return None;
        }
        let target = cx.resolve(target);
        let mut ty = got.target();
        let mut led = a.clone();
        // One can lead to the next.
        for _ in 0..4 {
            let to = self.lead_of(ty)?;
            led = self.led(&led, ty, mutable);
            let fits = match (target, to) {
                (Ty::Vec(e), to) => to
                    .element()
                    .is_some_and(|t| t == cx.resolve(*e) || matches!(cx.resolve(*e), Ty::Infer(_))),
                (target, to) => target == to,
            };
            if fits {
                return Some(Node::new(
                    Kind::Ref,
                    if mutable { "&mut" } else { "&" },
                    vec![led],
                ));
            }
            ty = to;
        }
        None
    }
}
