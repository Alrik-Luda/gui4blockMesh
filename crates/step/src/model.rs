//! What a STEP file is made of: representations with solids, placed in one another.

use std::collections::{HashMap, HashSet};

use glam::{DMat3, DVec3};

use crate::part21::{Part21, Value};
use crate::shapes::Shapes;

/// Turns and moves, for a part in an assembly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    turn: DMat3,
    shift: DVec3,
}

impl Placement {
    /// Leaves everything where it is.
    pub const NONE: Self = Self {
        turn: DMat3::IDENTITY,
        shift: DVec3::ZERO,
    };

    /// Where `point` goes.
    pub fn apply(&self, point: DVec3) -> DVec3 {
        self.turn * point + self.shift
    }

    /// This after `first`.
    fn after(&self, first: &Self) -> Self {
        Self {
            turn: self.turn * first.turn,
            shift: self.apply(first.shift),
        }
    }
}

/// A solid or a shell, or several faces that belong together.
#[derive(Clone, Debug)]
pub struct Body {
    /// Its name in the file, or the part's; may be empty.
    pub name: String,
    /// The faces, each with whether it is to be turned over.
    pub faces: Vec<(u64, bool)>,
    /// What to multiply its lengths by, for the file's unit.
    pub length: f64,
    /// What to multiply its angles by, for radians.
    pub angle: f64,
    /// Where it is in the whole: once for each time it is used.
    pub places: Vec<Placement>,
}

/// The units of one representation.
#[derive(Clone, Copy, Debug)]
struct Units {
    /// Metres per length.
    metres: f64,
    /// Radians per angle.
    radians: f64,
}

/// What a file holds.
#[derive(Debug)]
pub struct Model {
    /// Metres per unit of length.
    pub metres_per_unit: f64,
    /// The bodies.
    pub bodies: Vec<Body>,
}

/// Deepest nesting of assemblies.
const DEEPEST: usize = 40;
/// Most uses of all bodies together.
const MOST_PLACES: usize = 100_000;

/// A part placed in another: its representation, and how.
struct Use {
    child: u64,
    placement: Placement,
}

/// Reads what `file` holds.
pub fn read(file: &Part21) -> Model {
    let mut reader = Reader {
        file,
        units: HashMap::new(),
        same: HashMap::new(),
        unit: 0.001,
    };
    reader.read()
}

struct Reader<'a> {
    file: &'a Part21,
    /// The units by context.
    units: HashMap<u64, Units>,
    /// Representations that stand for the same part: each leads to another, the last to none.
    same: HashMap<u64, u64>,
    /// Metres per unit of the whole.
    unit: f64,
}

impl Reader<'_> {
    fn read(&mut self) -> Model {
        // The representations: every entity that lists items in a context.
        let mut representations: Vec<u64> = Vec::new();
        for name in [
            "SHAPE_REPRESENTATION",
            "ADVANCED_BREP_SHAPE_REPRESENTATION",
            "FACETED_BREP_SHAPE_REPRESENTATION",
            "MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
            "GEOMETRICALLY_BOUNDED_SURFACE_SHAPE_REPRESENTATION",
            "GEOMETRICALLY_BOUNDED_WIREFRAME_SHAPE_REPRESENTATION",
            "NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION",
        ] {
            representations.extend(self.file.all(name));
        }
        representations.sort_unstable();
        representations.dedup();
        let mut with_bodies: Vec<(u64, Vec<u64>)> = (representations.iter())
            .map(|id| (*id, self.file.entity(*id).arg(1).entities()))
            .collect();
        // The unit of the first body is that of the whole.
        let first = (with_bodies.iter())
            .find(|(_, items)| items.iter().any(|item| is_body(&self.file.entity(*item))))
            .map(|(id, _)| *id);
        if let Some(units) = first.map(|id| self.units_of(id)) {
            self.unit = units.metres;
        }

        let uses = self.uses();
        let names = self.part_names();
        // Where each part is, from the ones that are in no other.
        let mut children: HashMap<u64, Vec<&Use>> = HashMap::new();
        for (parent, used) in &uses {
            children.entry(*parent).or_default().push(used);
        }
        let used: HashSet<u64> = uses.iter().map(|(_, used)| used.child).collect();
        let mut places: HashMap<u64, Vec<Placement>> = HashMap::new();
        let mut roots: Vec<u64> = representations.iter().map(|id| self.part(*id)).collect();
        roots.sort_unstable();
        roots.dedup();
        let mut n_places = 0;
        let mut open: Vec<(u64, Placement, usize)> = (roots.into_iter())
            .filter(|part| !used.contains(part))
            .map(|part| (part, Placement::NONE, 0))
            .collect();
        while let Some((part, placement, depth)) = open.pop() {
            n_places += 1;
            if depth > DEEPEST || n_places > MOST_PLACES {
                break;
            }
            places.entry(part).or_default().push(placement);
            for used in children.get(&part).into_iter().flatten() {
                open.push((used.child, placement.after(&used.placement), depth + 1));
            }
        }

        let mut bodies = Vec::new();
        // The same solid can be listed twice, once outside the assembly: the uses in it count.
        let mut taken = HashSet::new();
        with_bodies.sort_by_key(|(id, _)| !used.contains(&self.part(*id)));
        for (id, items) in with_bodies {
            let part = self.part(id);
            let units = self.units_of(id);
            for item in items {
                if taken.contains(&item) {
                    continue;
                }
                let faces = self.faces_of(item, false, 0);
                if faces.is_empty() {
                    continue;
                }
                let own = match self.file.entity(item).arg(0) {
                    Value::Text(name) if !name.trim().is_empty() && name != "NONE" => {
                        Some(name.trim().to_string())
                    }
                    _ => None,
                };
                taken.insert(item);
                bodies.push(Body {
                    name: own
                        .or_else(|| names.get(&part).cloned())
                        .unwrap_or_default(),
                    faces,
                    length: units.metres / self.unit,
                    angle: units.radians,
                    places: places.get(&part).cloned().unwrap_or(vec![Placement::NONE]),
                });
            }
        }
        if bodies.is_empty() {
            // Solids no representation lists: better shown than left out.
            for name in [
                "MANIFOLD_SOLID_BREP",
                "BREP_WITH_VOIDS",
                "SHELL_BASED_SURFACE_MODEL",
            ] {
                for id in self.file.all(name) {
                    bodies.push(Body {
                        name: String::new(),
                        faces: self.faces_of(id, false, 0),
                        length: 1.0,
                        angle: 1.0,
                        places: vec![Placement::NONE],
                    });
                }
            }
        }
        Model {
            metres_per_unit: self.unit,
            bodies,
        }
    }

    /// The part representation `id` belongs to, named by one of its representations.
    fn part(&self, id: u64) -> u64 {
        let mut id = id;
        while let Some(next) = self.same.get(&id) {
            id = *next;
        }
        id
    }

    /// The uses of parts in others, each with the part it is in. Notes on the way which
    /// representations are the same part.
    fn uses(&mut self) -> Vec<(u64, Use)> {
        let mut placed = Vec::new();
        for name in [
            "SHAPE_REPRESENTATION_RELATIONSHIP",
            "REPRESENTATION_RELATIONSHIP",
        ] {
            for id in self.file.all(name) {
                let relation = self.file.entity(id);
                let args = (relation.part("REPRESENTATION_RELATIONSHIP"))
                    .filter(|args| args.len() >= 4)
                    .unwrap_or_else(|| &relation.parts[0].1);
                let ends = [2, 3].map(|i| args.get(i).and_then(Value::entity));
                let [Some(first), Some(second)] = ends else {
                    continue;
                };
                match relation.part("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION") {
                    Some(args) => {
                        let transformation = args.first().and_then(Value::entity);
                        placed.push((id, first, second, transformation));
                    }
                    None => {
                        let (first, second) = (self.part(first), self.part(second));
                        if first != second {
                            self.same.insert(first, second);
                        }
                    }
                }
            }
        }
        placed.sort_unstable();
        placed.dedup();
        let parts_of_products = self.representations_of_products();
        // The product each placement places, as its assembly says.
        let mut children: HashMap<u64, u64> = HashMap::new();
        for id in self.file.all("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
            let entity = self.file.entity(id);
            let child = (entity.arg(1).entity())
                .map(|shape| self.file.entity(shape))
                .and_then(|shape| self.file.entity(shape.arg(2).entity()?).arg(4).entity());
            if let (Some(relation), Some(child)) = (entity.arg(0).entity(), child) {
                children.insert(relation, child);
            }
        }
        let mut uses = Vec::new();
        for (id, first, second, transformation) in placed {
            let (first_part, second_part) = (self.part(first), self.part(second));
            // As a rule the first is placed in the second; the assembly knows for certain.
            let child = (children.get(&id)).and_then(|product| parts_of_products.get(product));
            let is_turned_round = child.is_some_and(|part| {
                self.part(*part) == second_part && self.part(*part) != first_part
            });
            let Some(frames) = transformation.and_then(|t| self.frames(t, first, second)) else {
                continue;
            };
            let (from, to) = if is_turned_round {
                (frames[1], frames[0])
            } else {
                (frames[0], frames[1])
            };
            let (child, parent) = if is_turned_round {
                (second_part, first_part)
            } else {
                (first_part, second_part)
            };
            if child == parent {
                continue;
            }
            uses.push((
                parent,
                Use {
                    child,
                    placement: to.after(&reversed(&from)),
                },
            ));
        }
        // A part can also be drawn into another as it is.
        for id in self.file.all("MAPPED_ITEM") {
            let entity = self.file.entity(id);
            let Some(map) = entity.arg(1).entity().map(|id| self.file.entity(id)) else {
                continue;
            };
            let ends = [
                map.arg(0).entity(),
                entity.arg(2).entity(),
                map.arg(1).entity(),
            ];
            let [Some(origin), Some(target), Some(child)] = ends else {
                continue;
            };
            let Some(parent) = self.representation_with(id) else {
                continue;
            };
            let frames = (
                self.placement(origin, child),
                self.placement(target, parent),
            );
            if let (Some(from), Some(to)) = frames {
                uses.push((
                    self.part(parent),
                    Use {
                        child: self.part(child),
                        placement: to.after(&reversed(&from)),
                    },
                ));
            }
        }
        uses
    }

    /// The representation that lists `item`.
    fn representation_with(&self, item: u64) -> Option<u64> {
        (["SHAPE_REPRESENTATION", "ADVANCED_BREP_SHAPE_REPRESENTATION"].iter())
            .flat_map(|name| self.file.all(name))
            .find(|id| self.file.entity(*id).arg(1).entities().contains(&item))
    }

    /// The two places an `ITEM_DEFINED_TRANSFORMATION` brings together, one in each
    /// representation.
    fn frames(&mut self, id: u64, first: u64, second: u64) -> Option<[Placement; 2]> {
        let entity = self.file.entity(id);
        Some([
            self.placement(entity.arg(2).entity()?, first)?,
            self.placement(entity.arg(3).entity()?, second)?,
        ])
    }

    /// The placement that brings the origin to axis system `id` of `representation`.
    fn placement(&mut self, id: u64, representation: u64) -> Option<Placement> {
        let units = self.units_of(representation);
        let shapes = Shapes {
            file: self.file,
            length: units.metres / self.unit,
            angle: units.radians,
        };
        let frame = shapes.frame(id)?;
        Some(Placement {
            turn: DMat3::from_cols(frame.x, frame.y, frame.z),
            shift: frame.origin,
        })
    }

    /// The representation of each product definition.
    fn representations_of_products(&self) -> HashMap<u64, u64> {
        (self.file.all("SHAPE_DEFINITION_REPRESENTATION").into_iter())
            .filter_map(|id| {
                let entity = self.file.entity(id);
                let shape = self.file.entity(entity.arg(0).entity()?);
                Some((shape.arg(2).entity()?, entity.arg(1).entity()?))
            })
            .collect()
    }

    /// The name of the product each part is the shape of.
    fn part_names(&self) -> HashMap<u64, String> {
        (self.representations_of_products().into_iter())
            .filter_map(|(definition, representation)| {
                let formation = self.file.entity(definition).arg(2).entity()?;
                let product = self.file.entity(formation).arg(2).entity()?;
                match self.file.entity(product).arg(1) {
                    Value::Text(name) if !name.trim().is_empty() => {
                        Some((self.part(representation), name.trim().to_string()))
                    }
                    _ => None,
                }
            })
            .collect()
    }

    /// The units of representation `id`; millimetres and radians if it does not say.
    fn units_of(&mut self, id: u64) -> Units {
        let context = self.file.entity(id).arg(2).entity().unwrap_or(0);
        if let Some(units) = self.units.get(&context) {
            return *units;
        }
        let mut units = Units {
            metres: 0.001,
            radians: 1.0,
        };
        let entity = self.file.entity(context);
        let assigned = entity
            .part("GLOBAL_UNIT_ASSIGNED_CONTEXT")
            .and_then(<[_]>::first);
        for unit in assigned.map(Value::entities).unwrap_or_default() {
            let entity = self.file.entity(unit);
            let Some(size) = self
                .unit_size(unit, 0)
                .filter(|s| *s > 0.0 && s.is_finite())
            else {
                continue;
            };
            if entity.part("LENGTH_UNIT").is_some() {
                units.metres = size;
            } else if entity.part("PLANE_ANGLE_UNIT").is_some() {
                units.radians = size;
            }
        }
        self.units.insert(context, units);
        units
    }

    /// How many metres or radians unit `id` has.
    fn unit_size(&self, id: u64, depth: usize) -> Option<f64> {
        let entity = self.file.entity(id);
        if let Some(args) = entity.part("SI_UNIT") {
            let args = args.get(args.len().checked_sub(2)?..)?;
            return Some(match &args[0] {
                Value::Enum(prefix) => match prefix.as_str() {
                    "KILO" => 1e3,
                    "DECI" => 1e-1,
                    "CENTI" => 1e-2,
                    "MILLI" => 1e-3,
                    "MICRO" => 1e-6,
                    "NANO" => 1e-9,
                    _ => 1.0,
                },
                _ => 1.0,
            });
        }
        let args = entity.part("CONVERSION_BASED_UNIT")?;
        if depth > 4 {
            return None;
        }
        let measure = self.file.entity(args.last()?.entity()?);
        let args = (measure.parts.iter())
            .map(|(_, args)| args)
            .find(|args| args.len() >= 2)?;
        Some(args[0].number()? * self.unit_size(args[1].entity()?, depth + 1)?)
    }

    /// The faces of a solid, a shell or a model of shells, each with whether it is turned
    /// over.
    fn faces_of(&self, id: u64, is_over: bool, depth: usize) -> Vec<(u64, bool)> {
        if depth > 6 {
            return Vec::new();
        }
        let entity = self.file.entity(id);
        let all = |ids: Vec<u64>, is_over: bool| -> Vec<(u64, bool)> {
            (ids.into_iter())
                .flat_map(|id| self.faces_of(id, is_over, depth + 1))
                .collect()
        };
        match entity.name() {
            "MANIFOLD_SOLID_BREP" | "FACETED_BREP" => {
                all(entity.arg(1).entity().into_iter().collect(), is_over)
            }
            "BREP_WITH_VOIDS" => {
                let mut shells: Vec<u64> = entity.arg(1).entity().into_iter().collect();
                shells.extend(entity.arg(2).entities());
                all(shells, is_over)
            }
            "SHELL_BASED_SURFACE_MODEL"
            | "FACE_BASED_SURFACE_MODEL"
            | "OPEN_SHELL"
            | "CLOSED_SHELL"
            | "CONNECTED_FACE_SET" => all(entity.arg(1).entities(), is_over),
            "ORIENTED_CLOSED_SHELL" | "ORIENTED_OPEN_SHELL" => all(
                entity.arg(2).entity().into_iter().collect(),
                is_over != !entity.arg(3).is_true(),
            ),
            "ORIENTED_FACE" => all(
                entity.arg(2).entity().into_iter().collect(),
                is_over != !entity.arg(3).is_true(),
            ),
            "ADVANCED_FACE" | "FACE_SURFACE" | "FACE" => vec![(id, is_over)],
            _ => Vec::new(),
        }
    }
}

/// True for what has faces.
fn is_body(entity: &crate::part21::Entity) -> bool {
    matches!(
        entity.name(),
        "MANIFOLD_SOLID_BREP"
            | "FACETED_BREP"
            | "BREP_WITH_VOIDS"
            | "SHELL_BASED_SURFACE_MODEL"
            | "FACE_BASED_SURFACE_MODEL"
    )
}

/// What undoes `placement`.
fn reversed(placement: &Placement) -> Placement {
    let turn = placement.turn.transpose();
    Placement {
        turn,
        shift: -(turn * placement.shift),
    }
}
