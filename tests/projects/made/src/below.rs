one!(m_below, 0);
macro_rules! two { ($name:ident) => { pub mod inner { one!($name, 77); } }; }
two!(m_nested);
