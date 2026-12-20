use fractional_index::FractionalIndex;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position(FractionalIndex);

impl Position {
    pub fn between(before: Option<&Position>, after: Option<&Position>) -> Option<Position> {
        FractionalIndex::new(before.map(|p| &p.0), after.map(|p| &p.0)).map(Position)
    }

    pub(crate) fn to_text(&self) -> String {
        self.0.to_string()
    }

    pub(crate) fn from_text(text: &str) -> Option<Position> {
        FractionalIndex::from_string(text).ok().map(Position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first() -> Position {
        Position::between(None, None).unwrap()
    }

    #[test]
    fn a_position_after_another_sorts_after_it() {
        let first = first();

        let second = Position::between(Some(&first), None).unwrap();

        assert!(first < second);
    }

    #[test]
    fn a_position_before_another_sorts_before_it() {
        let first = first();

        let earlier = Position::between(None, Some(&first)).unwrap();

        assert!(earlier < first);
    }

    #[test]
    fn a_position_between_two_others_sorts_between_them() {
        let first = first();
        let last = Position::between(Some(&first), None).unwrap();

        let middle = Position::between(Some(&first), Some(&last)).unwrap();

        assert!(first < middle && middle < last);
    }

    #[test]
    fn positions_can_always_be_squeezed_between_two_neighbours() {
        let first = first();
        let mut last = Position::between(Some(&first), None).unwrap();

        for _ in 0..200 {
            let squeezed = Position::between(Some(&first), Some(&last)).unwrap();
            assert!(first < squeezed && squeezed < last);
            last = squeezed;
        }
    }

    #[test]
    fn a_position_read_back_from_its_text_is_the_same() {
        let position = Position::between(Some(&first()), None).unwrap();

        assert_eq!(Position::from_text(&position.to_text()), Some(position));
    }

    #[test]
    fn a_text_that_is_not_a_position_is_refused() {
        assert_eq!(Position::from_text("not hex"), None);
    }

    #[test]
    fn neighbours_given_in_the_wrong_order_have_no_position_between_them() {
        let first = first();
        let last = Position::between(Some(&first), None).unwrap();

        assert_eq!(Position::between(Some(&last), Some(&first)), None);
    }
}
