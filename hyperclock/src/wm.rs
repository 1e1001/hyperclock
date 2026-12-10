use std::borrow::Cow;

use guillotiere::euclid::default::Box2D;

pub trait Window {
	fn title(&self) -> Cow<'_, str>;
	/// height -> width, may be called multiple times before rendering
	fn layout(&mut self, height: f32) -> f32;
	fn render(&mut self, area: Box2D<f32>);
}
