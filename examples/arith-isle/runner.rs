/// E-graph for the arithmetic ISLE example.
#[allow(dead_code, unused_variables, unused_imports, non_snake_case)]
#[allow(irrefutable_let_patterns, unused_assignments, non_camel_case_types)]
#[allow(unreachable_patterns, unreachable_code)]
#[path = "isle/arith.rs"]
pub(crate) mod arith;

pub type ConstructorVec<T> = Vec<T>;
pub const MAX_ISLE_RETURNS: usize = 1000;

use std::collections::{HashMap, HashSet};

use arith::{Context, *};

use compositional::ast::MinAST;
use compositional::define_language;
use compositional::egraph::core::{ClassId, EGraph, Node, NodeClass, NodeId};
use compositional::egraph::language::{Language, Term};

use log::debug;

define_language! {
    pub enum Arith {
        // Operators
        "Add" = Add(2),
        "Mul" = Mul(2),

        // Constants
        Num(u32),

        // Variables
        Var(String),
    }
}

impl Default for Id {
    fn default() -> Self {
        panic!("Id::default() should not be called directly");
    }
}

impl Id {
    pub fn class(&self) -> ClassId {
        match self {
            Id::C { c } => *c,
            Id::NC { c, .. } => *c,
        }
    }

    pub fn node(&self) -> NodeId {
        match self {
            Id::C { .. } => panic!("Id::C does not have a NodeId"),
            Id::NC { n, .. } => *n,
        }
    }
}

impl From<NodeClass> for Id {
    fn from(nc: NodeClass) -> Self {
        Id::NC {
            n: nc.node(),
            c: nc.class(),
        }
    }
}

impl From<ClassId> for Id {
    fn from(c: ClassId) -> Self {
        Id::C { c }
    }
}

pub struct Metrics {
    pub num_nodes: usize,
    pub num_classes: usize,
    pub class_visits: HashMap<ClassId, usize>,
    pub node_visits: HashMap<NodeId, usize>,
}

pub struct IsleRunner {
    pub egraph: EGraph<Arith, MinAST>,
    pub explored: HashSet<NodeClass>,
    pub metrics: Metrics,
}

impl IsleRunner {
    pub fn new() -> Self {
        IsleRunner {
            egraph: EGraph::new(MinAST),
            explored: HashSet::new(),
            metrics: Metrics {
                num_nodes: 0,
                num_classes: 0,
                class_visits: HashMap::new(),
                node_visits: HashMap::new(),
            },
        }
    }

    pub fn term_from_string(&self, s: &str) -> Term<Arith> {
        let term = s.parse::<Term<Arith>>().unwrap();
        term
    }

    pub fn add_term(&mut self, term: &Term<Arith>) -> Id {
        let (id, _) = self.egraph.add_term(term);
        Id::NC {
            n: id.node(),
            c: id.class(),
        }
    }

    fn refresh_metrics(&mut self) {
        self.metrics.num_nodes = self.egraph.num_nodes();
        self.metrics.num_classes = self.egraph.num_classes();
    }

    pub fn print_metrics(&mut self) {
        self.refresh_metrics();
        println!("Metrics:");
        println!("  Number of nodes: {}", self.metrics.num_nodes);
        println!("  Number of classes: {}", self.metrics.num_classes);
        println!("  Class visits: {:?}", self.metrics.class_visits);
        println!("  Node visits: {:?}", self.metrics.node_visits);
    }

    pub fn visit_node(&mut self, node_id: NodeId) {
        *self.metrics.node_visits.entry(node_id).or_insert(0) += 1;
        self.egraph.focus_node(node_id);
    }

    pub fn visit_class(&mut self, class_id: ClassId) {
        *self.metrics.class_visits.entry(class_id).or_insert(0) += 1;
        self.egraph.focus_class(class_id);
    }

    pub fn visit(&mut self, id: &Id) {
        match id {
            Id::C { c } => self.visit_class(*c),
            Id::NC { n, c } => {
                self.visit_node(*n);
                // self.visit_class(*c);
                // self.explored.insert(NodeClass::new(*n, *c));
            }
        }
    }
}

/// Context implements the external extractors/constructors we need for ISLE to actually store things
/// in the egraph. We also include some helper methods to allow an ISLE program to place ceertain
/// egraph operations like union and rebuild.
impl Context for IsleRunner {
    type extractor_num_returns = ContextIterWrapper<Vec<u32>, Self>;
    type constructor_num_returns = ContextIterWrapper<Vec<Id>, Self>;
    type extractor_var_returns = ContextIterWrapper<Vec<String>, Self>;
    type constructor_var_returns = ContextIterWrapper<Vec<Id>, Self>;
    type extractor_add_returns = ContextIterWrapper<Vec<(Id, Id)>, Self>;
    type constructor_add_returns = ContextIterWrapper<Vec<Id>, Self>;
    type extractor_mul_returns = ContextIterWrapper<Vec<(Id, Id)>, Self>;
    type constructor_mul_returns = ContextIterWrapper<Vec<Id>, Self>;
    type constructor_filter_explored_returns = ContextIterWrapper<Vec<Id>, Self>;
    type constructor_mark_explored_returns = ContextIterWrapper<Vec<Id>, Self>;

    fn extractor_num(&mut self, arg0: &arith::Id, returns: &mut Self::extractor_num_returns) -> () {
        debug!("extractor_num: arg0={:?}", arg0);
        self.visit(arg0);
        match arg0 {
            Id::C { c } => {
                let nodes = self.egraph.class(*c).nodes.clone();
                for node_id in &nodes {
                    self.visit_node(*node_id);
                    let node = self.egraph.get_node(*node_id);
                    match &node.root {
                        Arith::Num(value) => {
                            debug!("extractor_num: found Num({})", value);
                            returns.push(*value);
                        }
                        _ => {}
                    }
                }
            }
            Id::NC { n, c } => {
                let node = self.egraph.get_node(*n);
                match &node.root {
                    Arith::Num(value) => {
                        debug!("extractor_num: found Num({})", value);
                        returns.push(*value);
                    }
                    _ => {}
                }
            }
        }
    }

    fn constructor_num(&mut self, arg0: u32, returns: &mut Self::constructor_num_returns) -> () {
        debug!("constructor_num: arg0={}", arg0);
        let (id, added) = self.egraph.add_node(Node::new(Arith::Num(arg0), vec![]));
        if added {
            debug!(
                "constructor_num: inserted node Num({}) with id {:?}",
                arg0.clone(),
                id
            );
            constructor_new_child(self, &Id::from(id), &mut Vec::new());
        }
        returns.push(Id::from(id));
    }

    fn extractor_var(&mut self, arg0: &Id, returns: &mut Self::extractor_var_returns) -> () {
        debug!("extractor_var: arg0={:?}", arg0);
        self.visit(arg0);
        match arg0 {
            Id::C { c } => {
                let nodes = self.egraph.class(*c).nodes.clone();
                for node_id in &nodes {
                    self.visit_node(*node_id);
                    match &self.egraph.get_node(*node_id).root {
                        Arith::Var(value) => {
                            debug!("extractor_var: found Var({})", value);
                            returns.push(value.clone());
                        }
                        _ => {}
                    }
                }
            }
            Id::NC { n, c } => {
                let node = self.egraph.get_node(*n);
                match &node.root {
                    Arith::Var(value) => {
                        debug!("extractor_var: found Var({})", value);
                        returns.push(value.clone());
                    }
                    _ => {}
                }
            }
        }
    }

    fn constructor_var(&mut self, arg0: String, returns: &mut Self::constructor_var_returns) -> () {
        debug!("constructor_var: arg0={}", arg0);
        let (id, added) = self
            .egraph
            .add_node(Node::new(Arith::Var(arg0.clone()), vec![]));
        if added {
            debug!(
                "constructor_var: inserted node Var({}) with id {:?}",
                arg0.clone(),
                id
            );
            constructor_new_child(self, &Id::from(id), &mut Vec::new());
        }
        returns.push(Id::from(id));
    }

    fn extractor_add(&mut self, arg0: &Id, returns: &mut Self::extractor_add_returns) -> () {
        debug!("extractor_add: arg0={:?}", arg0);
        self.visit(arg0);
        match arg0 {
            Id::C { c } => {
                let nodes = self.egraph.class(*c).nodes.clone();
                for node_id in &nodes {
                    self.visit_node(*node_id);
                    let node = self.egraph.get_node(*node_id);
                    match &node.root {
                        Arith::Add => {
                            debug!(
                                "extractor_add: found Add({:?}, {:?})",
                                node.children[0], node.children[1]
                            );
                            returns.push((Id::from(node.children[0]), Id::from(node.children[1])));
                        }
                        _ => {}
                    }
                }
            }
            Id::NC { n, c } => {
                let node = self.egraph.get_node(*n);
                match &node.root {
                    Arith::Add => {
                        debug!(
                            "extractor_add: found Add({:?}, {:?})",
                            node.children[0], node.children[1]
                        );
                        returns.push((Id::from(node.children[0]), Id::from(node.children[1])));
                    }
                    _ => {}
                }
            }
        }
    }

    fn constructor_add(
        &mut self,
        arg0: &Id,
        arg1: &Id,
        returns: &mut Self::constructor_add_returns,
    ) -> () {
        debug!("constructor_add: arg0={:?}, arg1={:?}", arg0, arg1);
        let (id, added) = self
            .egraph
            .add_node(Node::new(Arith::Add, vec![arg0.class(), arg1.class()]));
        if added {
            debug!(
                "constructor_add: inserted node Add({:?}, {:?}) with id {:?}",
                arg0.clone(),
                arg1.clone(),
                id
            );
            constructor_new_child(self, &Id::from(id), &mut Vec::new());
        }
        returns.push(Id::from(id));
    }

    fn extractor_mul(&mut self, arg0: &Id, returns: &mut Self::extractor_mul_returns) -> () {
        debug!("extractor_mul: arg0={:?}", arg0);
        self.visit(arg0);
        match arg0 {
            Id::C { c } => {
                let nodes = self.egraph.class(*c).nodes.clone();
                for node_id in &nodes {
                    self.visit_node(*node_id);
                    let node = self.egraph.get_node(*node_id);
                    match &node.root {
                        Arith::Mul => {
                            debug!(
                                "extractor_mul: found Mul({:?}, {:?})",
                                node.children[0], node.children[1]
                            );
                            returns.push((Id::from(node.children[0]), Id::from(node.children[1])));
                        }
                        _ => {}
                    }
                }
            }
            Id::NC { n, c } => {
                let node = self.egraph.get_node(*n);
                match &node.root {
                    Arith::Mul => {
                        debug!(
                            "extractor_mul: found Mul({:?}, {:?})",
                            node.children[0], node.children[1]
                        );
                        returns.push((Id::from(node.children[0]), Id::from(node.children[1])));
                    }
                    _ => {}
                }
            }
        }
    }

    fn constructor_mul(
        &mut self,
        arg0: &Id,
        arg1: &Id,
        returns: &mut Self::constructor_mul_returns,
    ) -> () {
        debug!("constructor_mul: arg0={:?}, arg1={:?}", arg0, arg1);
        let (id, added) = self
            .egraph
            .add_node(Node::new(Arith::Mul, vec![arg0.class(), arg1.class()]));
        if added {
            debug!(
                "constructor_mul: inserted node Mul({:?}, {:?}) with id {:?}",
                arg0.clone(),
                arg1.clone(),
                id
            );
            constructor_new_child(self, &Id::from(id), &mut Vec::new());
        }
        returns.push(Id::from(id));
    }

    /// Helper method to perform a union of two classes in the e-graph.
    /// This is used by the ISLE program to merge equivalent expressions.
    /// Without this, rules just invoke other rules but never actually merge anything in the e-graph.
    fn constructor_union(&mut self, arg0: &Id, arg1: &Id) -> Id {
        debug!("constructor_union: arg0={:?}, arg1={:?}", arg0, arg1);
        let merged = self.egraph.union(arg0.class(), arg1.class());
        if merged {
            debug!(
                "constructor_union: merged classes {:?} and {:?}",
                arg0.class(),
                arg1.class()
            );
            // remove parents of merged class from explored set, since they may now be able to explore new nodes
            let merged_class = self.egraph.find(arg0.class());
            let parents = self.egraph.class(merged_class).parents.clone();
            for parent in parents {
                if self.explored.remove(&parent) {
                    debug!(
                        "constructor_union: removed parent class {:?} from explored set",
                        parent
                    );
                }
            }
        } else {
            debug!(
                "constructor_union: classes {:?} and {:?} were already merged",
                arg0.class(),
                arg1.class()
            );
        }
        Id::from(self.egraph.find(arg0.class()))
    }

    /// Helper method to perform a rebuild of the e-graph.
    fn constructor_rebuild(&mut self, arg0: &Id) -> Id {
        debug!("constructor_rebuild: arg0={:?}", arg0);
        self.egraph.rebuild();
        Id::from(self.egraph.find(arg0.class()))
    }

    fn constructor_filter_explored(
        &mut self,
        arg0: &Id,
        returns: &mut Self::constructor_filter_explored_returns,
    ) {
        debug!("constructor_filter_explored: arg0={:?}", arg0);
        match arg0 {
            Id::C { c: _ } => {
                debug!("constructor_filter_explored: arg0 is a class, filtering nodes");
                for node_id in &self.egraph.class(arg0.class()).nodes {
                    let node_class = NodeClass::new(*node_id, arg0.class());
                    if !self.explored.contains(&node_class) {
                        debug!(
                            "constructor_filter_explored: node {:?} is not explored, returning",
                            node_class
                        );
                        returns.push(Id::from(node_class));
                    } else {
                        debug!(
                            "constructor_filter_explored: node {:?} is explored, skipping",
                            node_class
                        );
                    }
                }
            }
            Id::NC { n, c } => {
                debug!(
                    "constructor_filter_explored: arg0 is a node with class {:?}, checking if explored",
                    c
                );
                if !self.explored.contains(&NodeClass::new(*n, *c)) {
                    debug!("constructor_filter_explored: arg0 is not explored, returning arg0");
                    returns.push(arg0.clone());
                } else {
                    debug!("constructor_filter_explored: arg0 is explored, returning empty");
                }
            }
        }
    }

    fn constructor_mark_explored(
        &mut self,
        arg0: &Id,
        returns: &mut Self::constructor_mark_explored_returns,
    ) -> () {
        // debug!("constructor_mark_explored: arg0={:?}", arg0);
        match arg0 {
            Id::C { c: _ } => {
                debug!(
                    "constructor_mark_explored: arg0={:?} is a class, cannot mark as explored",
                    arg0
                );
            }
            Id::NC { n, c } => {
                let node_class = NodeClass::new(*n, *c);
                debug!(
                    "constructor_mark_explored: marking {:?} as explored",
                    node_class
                );
                self.explored.insert(node_class);
            }
        }
        returns.push(arg0.clone());
    }
}

impl IsleRunner
where
    Self: Context,
{
    pub fn run(&mut self, root: &Id) {
        constructor_explore(self, &root, &mut Vec::new());
    }
}
