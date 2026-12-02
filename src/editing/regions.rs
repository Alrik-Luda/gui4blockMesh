//! Regions: blockMesh's cell zones, the name after a block's corners
//! (`hex (…) zoneName (n n n) …`, the model's `Block::zone`). Assign region, the block menu
//! and the region row of Edit block all go through [`commands_to_set_region`].

use std::collections::BTreeSet;

use dialects::openfoam14::is_valid_word;
use mesh_model::{BlockId, BlockMeshModel, ModelCommand};
use text_src::{Message, ReportId, report};

/// The region names in use, sorted.
pub fn region_names(model: &BlockMeshModel) -> Vec<String> {
    model
        .iter_blocks()
        .filter_map(|(_, block)| block.zone.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// What is wrong with `name` as a region name, if anything: it must be one dictionary word.
pub fn region_name_problem(name: &str) -> Option<Message<ReportId>> {
    if name.is_empty() {
        return Some(Message::new(report::regions::NAME_MISSING));
    }
    (!is_valid_word(name)).then(|| {
        Message::new(report::edit::NOT_A_SINGLE_WORD)
            .with("name", name)
            .with_text("rules", Message::new(report::edit::WORD_RULES))
    })
}

/// What setting a region changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegionChange {
    /// The commands, as one undoable step.
    pub commands: Vec<ModelCommand>,
    /// How many blocks changed region.
    pub n_changed: usize,
}

/// The commands that put `blocks` into the region `region` (`None`: into no region). Blocks
/// already there are left alone. An error for a name that is not one word.
pub fn commands_to_set_region(
    model: &BlockMeshModel,
    blocks: &[BlockId],
    region: Option<&str>,
) -> Result<RegionChange, Message<ReportId>> {
    if let Some(problem) = region.and_then(region_name_problem) {
        return Err(problem);
    }
    let mut change = RegionChange::default();
    for id in blocks {
        let Some(block) = model.block(*id) else {
            continue;
        };
        if block.zone.as_deref() == region {
            continue;
        }
        let mut moved = block.clone();
        moved.zone = region.map(str::to_string);
        change.commands.push(ModelCommand::set_block(*id, moved));
        change.n_changed += 1;
    }
    Ok(change)
}

/// A note for the status line on what `change` did to `n_asked` blocks.
pub fn region_note(
    change: &RegionChange,
    n_asked: usize,
    region: Option<&str>,
) -> Message<ReportId> {
    let target = match region {
        Some(name) => Message::new(report::common::REGION_NAMED).with("name", name),
        None => Message::new(report::common::NO_REGION),
    };
    let blocks = |n: usize| Message::new(report::count::BLOCKS).with("n", n);
    match (change.n_changed, n_asked) {
        (0, _) => Message::new(report::regions::IN_REGION_ALREADY).with_text("region", target),
        (n, asked) if n == asked => Message::new(report::regions::PUT_INTO)
            .with_text("blocks", blocks(n))
            .with_text("region", target),
        (n, asked) => Message::new(report::regions::PUT_INTO_SOME_THERE)
            .with_text("blocks", blocks(n))
            .with_text("region", target)
            .with("n_there", asked - n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    fn two_blocks() -> BlockMeshModel {
        let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) \
                    (2 0 0) (2 1 0) (2 0 1) (2 1 1)); blocks (hex (0 1 2 3 4 5 6 7) heater \
                    (2 2 2) simpleGrading (1 1 1) hex (1 8 9 2 5 10 11 6) (2 2 2) \
                    simpleGrading (1 1 1));";
        dialects::openfoam14::OpenFoam14
            .read(text, &foam_dict::NoIncludes)
            .unwrap()
            .model
    }

    #[test]
    fn blocks_go_into_a_region_and_out_of_it() {
        let model = two_blocks();
        assert_eq!(region_names(&model), vec!["heater".to_string()]);
        let ids: Vec<BlockId> = model.iter_blocks().map(|(id, _)| id).collect();
        let change = commands_to_set_region(&model, &ids, Some("heater")).unwrap();
        assert_eq!(change.n_changed, 1, "the first is there already");
        assert_eq!(
            region_note(&change, 2, Some("heater")).to_string(),
            "1 block put into region heater; 1 there already."
        );
        let mut model = model;
        for command in change.commands {
            command.apply(&mut model).unwrap();
        }
        assert!(
            model
                .iter_blocks()
                .all(|(_, b)| b.zone.as_deref() == Some("heater"))
        );
        let out = commands_to_set_region(&model, &ids[..1], None).unwrap();
        assert_eq!(out.n_changed, 1);
        assert!(commands_to_set_region(&model, &ids, Some("two words")).is_err());
        assert!(region_name_problem("12").is_some());
        assert!(region_name_problem("fluid_1").is_none());
    }
}
