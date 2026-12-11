pub mod props;

use crate::dataset::{DataSet, NodeIdx, Prim, RelIdx, WayIdx};
use crate::geo::{BBox, LatLon};
use crate::{Member, Meta, Tags};

pub struct Builder {
    pub ds: DataSet,
    next: i64,
}

impl Default for Builder {
    fn default() -> Self {
        Builder::new()
    }
}

impl Builder {
    pub fn new() -> Self {
        Builder { ds: DataSet::new(), next: 0 }
    }

    pub fn meta(&mut self) -> Meta {
        self.next += 1;
        Meta { id: self.next, version: 1, ..Default::default() }
    }

    pub fn node(&mut self, lat: f64, lon: f64, tags: &[(&str, &str)]) -> NodeIdx {
        let (m, t) = (self.meta(), self.ds.make_tags(tags.iter().copied()));
        self.ds.load_node(m, t, LatLon::from_degrees(lat, lon))
    }

    pub fn point(&mut self, lat: f64, lon: f64) -> NodeIdx {
        let m = self.meta();
        self.ds.load_node(m, Tags::default(), LatLon::from_degrees(lat, lon))
    }

    pub fn way(&mut self, nodes: &[NodeIdx], tags: &[(&str, &str)]) -> WayIdx {
        let (m, t) = (self.meta(), self.ds.make_tags(tags.iter().copied()));
        self.ds.load_way(m, t, nodes.to_vec())
    }

    pub fn rel(&mut self, members: &[(Prim, &str)], tags: &[(&str, &str)]) -> RelIdx {
        let (m, t) = (self.meta(), self.ds.make_tags(tags.iter().copied()));
        let members = members.iter().map(|&(prim, role)| Member { prim, role: self.ds.intern(role) }).collect();
        self.ds.load_relation(m, t, members)
    }

    pub fn done(mut self) -> DataSet {
        self.ds.finish_load();
        self.ds
    }
}

#[derive(Debug, PartialEq)]
pub struct Derived {
    way_boxes: Vec<Option<BBox>>,
    parent_ways: Vec<Vec<WayIdx>>,
    relations_of: Vec<Vec<RelIdx>>,
    node_indexed: Vec<bool>,
    nodes_in: Vec<Vec<NodeIdx>>,
    ways_in: Vec<Vec<WayIdx>>,
}

pub fn derived(ds: &DataSet, boxes: &[BBox]) -> Derived {
    Derived {
        way_boxes: ds.way_indices().map(|w| ds.way_bbox(w)).collect(),
        parent_ways: ds.node_indices().map(|n| ds.parent_ways(n)).collect(),
        relations_of: ds
            .prims()
            .map(|p| {
                let mut v = ds.relations_of(p).to_vec();
                v.sort_unstable();
                v
            })
            .collect(),
        node_indexed: ds.node_indices().map(|n| ds.node_in_index(n)).collect(),
        nodes_in: boxes.iter().map(|b| ds.nodes_in(b)).collect(),
        ways_in: boxes.iter().map(|b| ds.ways_in(b)).collect(),
    }
}
