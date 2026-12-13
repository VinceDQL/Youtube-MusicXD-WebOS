// UI Framework with Spatial Navigation for TV Remote
// Implements focus management, directional navigation, and component system

use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use parking_lot::RwLock;
use tracing::{debug, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FocusKey(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavAction {
    Focus(FocusKey),
    Press(FocusKey),
    Arrow(FocusKey, Direction),
    Back,
    Home,
}

pub struct FocusManager {
    // Focus tree: parent -> children
    focus_tree: HashMap<FocusKey, FocusNode>,
    // Current focused element
    current_focus: Option<FocusKey>,
    // Focus stack for nested containers
    focus_stack: Vec<FocusKey>,
    // Key generator
    next_key: usize,
    // Spatial layout for directional navigation
    layout: SpatialLayout,
}

struct FocusNode {
    key: FocusKey,
    parent: Option<FocusKey>,
    children: Vec<FocusKey>,
    bounds: Rect,
    focusable: bool,
    on_focus: Option<Box<dyn Fn() + Send + Sync>>,
    on_blur: Option<Box<dyn Fn() + Send + Sync>>,
    on_press: Option<Box<dyn Fn() + Send + Sync>>,
    on_arrow: Option<Box<dyn Fn(Direction) -> bool + Send + Sync>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    pub fn distance_to(&self, other: &Rect) -> f32 {
        let (cx1, cy1) = self.center();
        let (cx2, cy2) = other.center();
        ((cx1 - cx2).powi(2) + (cy1 - cy2).powi(2)).sqrt()
    }
}

struct SpatialLayout {
    // Grid-based spatial index for fast neighbor lookup
    grid: HashMap<(i32, i32), Vec<FocusKey>>,
    cell_size: f32,
}

impl FocusManager {
    pub fn new() -> Self {
        Self {
            focus_tree: HashMap::new(),
            current_focus: None,
            focus_stack: Vec::new(),
            next_key: 1,
            layout: SpatialLayout {
                grid: HashMap::new(),
                cell_size: 200.0,
            },
        }
    }

    pub fn register(&mut self, bounds: Rect, focusable: bool) -> FocusKey {
        let key = FocusKey(self.next_key);
        self.next_key += 1;

        let node = FocusNode {
            key,
            parent: self.focus_stack.last().copied(),
            children: Vec::new(),
            bounds,
            focusable,
            on_focus: None,
            on_blur: None,
            on_press: None,
            on_arrow: None,
        };

        // Add to parent's children
        if let Some(parent_key) = node.parent {
            if let Some(parent) = self.focus_tree.get_mut(&parent_key) {
                parent.children.push(key);
            }
        }

        self.focus_tree.insert(key, node);
        self.update_spatial_index(key, bounds);

        key
    }

    pub fn register_with_callbacks(
        &mut self,
        bounds: Rect,
        focusable: bool,
        on_focus: Option<Box<dyn Fn() + Send + Sync>>,
        on_blur: Option<Box<dyn Fn() + Send + Sync>>,
        on_press: Option<Box<dyn Fn() + Send + Sync>>,
        on_arrow: Option<Box<dyn Fn(Direction) -> bool + Send + Sync>>,
    ) -> FocusKey {
        let key = self.register(bounds, focusable);

        if let Some(node) = self.focus_tree.get_mut(&key) {
            node.on_focus = on_focus;
            node.on_blur = on_blur;
            node.on_press = on_press;
            node.on_arrow = on_arrow;
        }

        key
    }

    pub fn unregister(&mut self, key: FocusKey) {
        if let Some(node) = self.focus_tree.remove(&key) {
            // Remove from parent's children
            if let Some(parent_key) = node.parent {
                if let Some(parent) = self.focus_tree.get_mut(&parent_key) {
                    parent.children.retain(|&k| k != key);
                }
            }

            // Remove from spatial index
            self.remove_from_spatial_index(key, node.bounds);

            // If this was focused, clear focus
            if self.current_focus == Some(key) {
                self.current_focus = None;
            }

            // Remove from focus stack
            self.focus_stack.retain(|&k| k != key);
        }
    }

    pub fn push_container(&mut self, key: FocusKey) {
        self.focus_stack.push(key);
    }

    pub fn pop_container(&mut self) {
        self.focus_stack.pop();
    }

    pub fn set_focus(&mut self, key: FocusKey) -> bool {
        if let Some(node) = self.focus_tree.get(&key) {
            if !node.focusable {
                return false;
            }
        }

        // Blur current
        if let Some(current) = self.current_focus {
            if let Some(node) = self.focus_tree.get(&current) {
                if let Some(cb) = &node.on_blur {
                    cb();
                }
            }
        }

        // Focus new
        if let Some(node) = self.focus_tree.get(&key) {
            if let Some(cb) = &node.on_focus {
                cb();
            }
        }

        self.current_focus = Some(key);
        true
    }

    pub fn focus_next(&mut self, direction: Direction) -> bool {
        let current = match self.current_focus {
            Some(k) => k,
            None => return self.focus_first(),
        };

        if let Some(node) = self.focus_tree.get(&current) {
            // Try custom arrow handler first
            if let Some(handler) = &node.on_arrow {
                if handler(direction) {
                    return true;
                }
            }
        }

        // Spatial navigation
        self.find_neighbor(current, direction)
    }

    fn find_neighbor(&mut self, current: FocusKey, direction: Direction) -> bool {
        let current_bounds = match self.focus_tree.get(&current) {
            Some(n) => n.bounds,
            None => return false,
        };

        let (cx, cy) = current_bounds.center();

        // Search in spatial grid
        let mut candidates = Vec::new();
        let search_radius = 3; // Grid cells to search

        for dx in -search_radius..=search_radius {
            for dy in -search_radius..=search_radius {
                let cell = (
                    (cx / self.layout.cell_size) as i32 + dx,
                    (cy / self.layout.cell_size) as i32 + dy,
                );
                if let Some(keys) = self.layout.grid.get(&cell) {
                    for &key in keys {
                        if key == current {
                            continue;
                        }
                        if let Some(node) = self.focus_tree.get(&key) {
                            if !node.focusable {
                                continue;
                            }
                            // Check if in the right direction
                            if self.is_in_direction(&current_bounds, &node.bounds, direction) {
                                candidates.push((key, node.bounds.distance_to(&current_bounds)));
                            }
                        }
                    }
                }
            }
        }

        // Sort by distance and pick closest
        candidates.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());

        for (key, _) in candidates {
            if self.set_focus(key) {
                return true;
            }
        }

        false
    }

    fn is_in_direction(&self, from: &Rect, to: &Rect, direction: Direction) -> bool {
        let (fx, fy) = from.center();
        let (tx, ty) = to.center();

        match direction {
            Direction::Up => ty < fy && (tx - fx).abs() < from.width.max(from.height),
            Direction::Down => ty > fy && (tx - fx).abs() < from.width.max(from.height),
            Direction::Left => tx < fx && (ty - fy).abs() < from.width.max(from.height),
            Direction::Right => tx > fx && (ty - fy).abs() < from.width.max(from.height),
        }
    }

    fn focus_first(&mut self) -> bool {
        // Find first focusable element in tree
        for (&key, node) in &self.focus_tree {
            if node.focusable && node.parent.is_none() {
                return self.set_focus(key);
            }
        }
        false
    }

    pub fn press_focused(&mut self) -> bool {
        if let Some(key) = self.current_focus {
            if let Some(node) = self.focus_tree.get(&key) {
                if let Some(cb) = &node.on_press {
                    cb();
                    return true;
                }
            }
        }
        false
    }

    pub fn current_focus(&self) -> Option<FocusKey> {
        self.current_focus
    }

    pub fn is_focused(&self, key: FocusKey) -> bool {
        self.current_focus == Some(key)
    }

    fn update_spatial_index(&mut self, key: FocusKey, bounds: Rect) {
        let (cx, cy) = bounds.center();
        let cell = (
            (cx / self.layout.cell_size) as i32,
            (cy / self.layout.cell_size) as i32,
        );
        self.layout.grid.entry(cell).or_default().push(key);
    }

    fn remove_from_spatial_index(&mut self, key: FocusKey, bounds: Rect) {
        let (cx, cy) = bounds.center();
        let cell = (
            (cx / self.layout.cell_size) as i32,
            (cy / self.layout.cell_size) as i32,
        );
        if let Some(keys) = self.layout.grid.get_mut(&cell) {
            keys.retain(|&k| k != key);
            if keys.is_empty() {
                self.layout.grid.remove(&cell);
            }
        }
    }

    pub fn update_bounds(&mut self, key: FocusKey, bounds: Rect) {
        let old_bounds = match self.focus_tree.get(&key) {
            Some(node) => node.bounds,
            None => return,
        };
        self.remove_from_spatial_index(key, old_bounds);
        if let Some(node) = self.focus_tree.get_mut(&key) {
            node.bounds = bounds;
        }
        self.update_spatial_index(key, bounds);
    }
}

// Component trait for UI elements
pub trait Component: Send + Sync {
    fn render(&mut self, renderer: &mut crate::render::Renderer, focused: bool);
    fn bounds(&self) -> Rect;
    fn focus_key(&self) -> FocusKey;
    fn handle_input(&mut self, action: NavAction) -> bool;
    fn is_focusable(&self) -> bool;
    fn children(&self) -> Vec<&dyn Component> { Vec::new() }
    fn children_mut(&mut self) -> Vec<&mut dyn Component> { Vec::new() }
}

// Button component
pub struct Button {
    key: FocusKey,
    bounds: Rect,
    label: String,
    focused: bool,
    active: bool,
    on_press: Option<Box<dyn Fn() + Send + Sync>>,
}

impl Button {
    pub fn new(focus_mgr: &mut FocusManager, x: f32, y: f32, width: f32, height: f32, label: &str) -> Self {
        let bounds = Rect::new(x, y, width, height);
        let key = focus_mgr.register(bounds, true);

        Self {
            key,
            bounds,
            label: label.to_string(),
            focused: false,
            active: false,
            on_press: None,
        }
    }

    pub fn set_on_press(&mut self, cb: Box<dyn Fn() + Send + Sync>) {
        self.on_press = Some(cb);
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

impl Component for Button {
    fn render(&mut self, renderer: &mut crate::render::Renderer, focused: bool) {
        self.focused = focused;

        let bg_color = if focused {
            [1.0, 1.0, 1.0, 1.0]
        } else if self.active {
            [1.0, 0.0, 0.2, 1.0]
        } else {
            [0.15, 0.15, 0.2, 1.0]
        };

        let text_color = if focused {
            [0.04, 0.04, 0.06, 1.0]
        } else {
            [1.0, 1.0, 1.0, 1.0]
        };

        renderer.draw_rect(self.bounds.x, self.bounds.y, self.bounds.width, self.bounds.height, bg_color, self.bounds.height * 0.5);

        let text_x = self.bounds.x + (self.bounds.width - self.label.len() as f32 * 0.6 * 28.0) * 0.5;
        let text_y = self.bounds.y + (self.bounds.height - 28.0) * 0.5;
        renderer.draw_text(&self.label, text_x, text_y, 28.0, text_color, "manrope_bold");
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn focus_key(&self) -> FocusKey {
        self.key
    }

    fn handle_input(&mut self, action: NavAction) -> bool {
        match action {
            NavAction::Focus(key) if key == self.key => true,
            NavAction::Press(key) if key == self.key => {
                if let Some(cb) = &self.on_press {
                    cb();
                }
                true
            }
            _ => false,
        }
    }

    fn is_focusable(&self) -> bool {
        true
    }
}

// Container component for grouping
pub struct Container {
    key: FocusKey,
    bounds: Rect,
    children: Vec<Box<dyn Component>>,
    focused_child: Option<usize>,
    wrap_navigation: bool,
}

impl Container {
    pub fn new(focus_mgr: &mut FocusManager, x: f32, y: f32, width: f32, height: f32) -> Self {
        let bounds = Rect::new(x, y, width, height);
        let key = focus_mgr.register(bounds, false);

        Self {
            key,
            bounds,
            children: Vec::new(),
            focused_child: None,
            wrap_navigation: false,
        }
    }

    pub fn add_child(&mut self, child: Box<dyn Component>) {
        self.children.push(child);
    }

    pub fn set_wrap(&mut self, wrap: bool) {
        self.wrap_navigation = wrap;
    }
}

impl Component for Container {
    fn render(&mut self, renderer: &mut crate::render::Renderer, focused: bool) {
        for (i, child) in self.children.iter_mut().enumerate() {
            let child_focused = self.focused_child == Some(i) && focused;
            child.render(renderer, child_focused);
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn focus_key(&self) -> FocusKey {
        self.key
    }

    fn handle_input(&mut self, action: NavAction) -> bool {
        // Forward to focused child
        if let Some(idx) = self.focused_child {
            if let Some(child) = self.children.get_mut(idx) {
                if child.handle_input(action) {
                    return true;
                }
            }
        }

        // Handle container-level navigation
        match action {
            NavAction::Arrow(_, Direction::Down) | NavAction::Arrow(_, Direction::Right) => {
                self.focus_next();
                true
            }
            NavAction::Arrow(_, Direction::Up) | NavAction::Arrow(_, Direction::Left) => {
                self.focus_prev();
                true
            }
            NavAction::Press(_) => {
                if let Some(idx) = self.focused_child {
                    if let Some(child) = self.children.get_mut(idx) {
                        return child.handle_input(action);
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn is_focusable(&self) -> bool {
        false
    }

    fn children(&self) -> Vec<&dyn Component> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }

    fn children_mut(&mut self) -> Vec<&mut dyn Component> {
        self.children.iter_mut().map(|c| c.as_mut() as &mut dyn Component).collect()
    }
}

impl Container {
    fn focus_next(&mut self) {
        if self.children.is_empty() {
            return;
        }

        let next = match self.focused_child {
            Some(i) => {
                if i + 1 < self.children.len() {
                    i + 1
                } else if self.wrap_navigation {
                    0
                } else {
                    i
                }
            }
            None => 0,
        };

        self.focused_child = Some(next);
    }

    fn focus_prev(&mut self) {
        if self.children.is_empty() {
            return;
        }

        let prev = match self.focused_child {
            Some(i) => {
                if i > 0 {
                    i - 1
                } else if self.wrap_navigation {
                    self.children.len() - 1
                } else {
                    i
                }
            }
            None => self.children.len() - 1,
        };

        self.focused_child = Some(prev);
    }
}

// Input handler for TV remote
pub struct InputHandler {
    focus_manager: Arc<RwLock<FocusManager>>,
    key_states: HashMap<i32, bool>,
    axis_states: HashMap<i32, i16>,
    button_states: HashMap<i32, bool>,
    repeat_delay: std::time::Instant,
    repeat_interval: std::time::Duration,
}

impl InputHandler {
    pub fn new() -> Self {
        Self {
            focus_manager: Arc::new(RwLock::new(FocusManager::new())),
            key_states: HashMap::new(),
            axis_states: HashMap::new(),
            button_states: HashMap::new(),
            repeat_delay: std::time::Instant::now(),
            repeat_interval: std::time::Duration::from_millis(150),
        }
    }

    pub fn focus_manager(&self) -> Arc<RwLock<FocusManager>> {
        self.focus_manager.clone()
    }

    pub fn handle_key_down(&mut self, keycode: sdl2::keyboard::Keycode) {
        let key = keycode.into_i32();
        self.key_states.insert(key, true);

        let action = match keycode {
            sdl2::keyboard::Keycode::Up => NavAction::Arrow(self.current_focus(), Direction::Up),
            sdl2::keyboard::Keycode::Down => NavAction::Arrow(self.current_focus(), Direction::Down),
            sdl2::keyboard::Keycode::Left => NavAction::Arrow(self.current_focus(), Direction::Left),
            sdl2::keyboard::Keycode::Right => NavAction::Arrow(self.current_focus(), Direction::Right),
            sdl2::keyboard::Keycode::Return | sdl2::keyboard::Keycode::Space => NavAction::Press(self.current_focus()),
            sdl2::keyboard::Keycode::Escape => NavAction::Back,
            sdl2::keyboard::Keycode::Home => NavAction::Home,
            _ => return,
        };

        self.dispatch_action(action);
    }

    pub fn handle_key_up(&mut self, keycode: sdl2::keyboard::Keycode) {
        self.key_states.insert(keycode.into_i32(), false);
    }

    pub fn handle_axis(&mut self, axis: i32, value: i16) {
        self.axis_states.insert(axis, value);

        // Handle analog stick as directional input
        let threshold = 8000;
        if axis == 0 { // Left stick X
            if value > threshold {
                self.dispatch_action(NavAction::Arrow(self.current_focus(), Direction::Right));
            } else if value < -threshold {
                self.dispatch_action(NavAction::Arrow(self.current_focus(), Direction::Left));
            }
        } else if axis == 1 { // Left stick Y
            if value > threshold {
                self.dispatch_action(NavAction::Arrow(self.current_focus(), Direction::Down));
            } else if value < -threshold {
                self.dispatch_action(NavAction::Arrow(self.current_focus(), Direction::Up));
            }
        }
    }

    pub fn handle_button_down(&mut self, button: i32) {
        self.button_states.insert(button, true);

        let action = match button {
            0 => NavAction::Press(self.current_focus()), // A button
            1 => NavAction::Back, // B button
            _ => return,
        };

        self.dispatch_action(action);
    }

    pub fn handle_button_up(&mut self, button: i32) {
        self.button_states.insert(button, false);
    }

    fn current_focus(&self) -> FocusKey {
        self.focus_manager.read().current_focus().unwrap_or(FocusKey(0))
    }

    fn dispatch_action(&mut self, action: NavAction) {
        let mut fm = self.focus_manager.write();
        match action {
            NavAction::Arrow(_, dir) => {
                fm.focus_next(dir);
            }
            NavAction::Press(key) => {
                if let Some(node) = fm.focus_tree.get(&key) {
                    if let Some(cb) = &node.on_press {
                        cb();
                    }
                }
            }
            NavAction::Back => {
                // Handled by app
            }
            NavAction::Home => {
                // Handled by app
            }
            _ => {}
        }
    }

    pub fn update(&mut self, _dt: f32) {
        // Handle key repeat for held keys
        // This would be expanded for continuous navigation
    }
}

impl Default for InputHandler {
    fn default() -> Self {
        Self::new()
    }
}