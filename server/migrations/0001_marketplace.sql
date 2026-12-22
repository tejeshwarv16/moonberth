-- Times are Unix seconds; money is whole rupees.
CREATE TABLE agencies (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  phone TEXT NOT NULL,
  email TEXT NOT NULL,
  city TEXT NOT NULL,
  upi TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'suspended')),
  demo INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);

CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  email TEXT NOT NULL UNIQUE COLLATE NOCASE,
  phone TEXT NOT NULL,
  password TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('customer', 'owner', 'manager', 'driver', 'maintenance', 'admin')),
  agency_id INTEGER REFERENCES agencies (id),
  active INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,
  CHECK ((role IN ('customer', 'admin')) = (agency_id IS NULL))
);
CREATE INDEX users_agency ON users (agency_id);

CREATE TABLE sessions (
  token TEXT PRIMARY KEY, -- SHA-256 of the cookie
  user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE INDEX sessions_user ON sessions (user_id);

CREATE TABLE routes (
  id INTEGER PRIMARY KEY,
  from_code TEXT NOT NULL, from_name TEXT NOT NULL,
  to_code TEXT NOT NULL, to_name TEXT NOT NULL,
  km INTEGER NOT NULL,
  minutes INTEGER NOT NULL,
  board TEXT NOT NULL, -- JSON list of stops
  "drop" TEXT NOT NULL,
  line TEXT NOT NULL, -- JSON list of [lng, lat]
  UNIQUE (from_code, to_code)
);

CREATE TABLE buses (
  id INTEGER PRIMARY KEY,
  agency_id INTEGER NOT NULL REFERENCES agencies (id),
  name TEXT NOT NULL,
  reg TEXT NOT NULL UNIQUE COLLATE NOCASE,
  layout TEXT NOT NULL CHECK (layout IN ('seats22', 'seats21', 'mixed', 'sleeper', 'suites')),
  livery INTEGER NOT NULL,
  amenities TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'maintenance', 'retired'))
);
CREATE INDEX buses_agency ON buses (agency_id);

CREATE TABLE trips (
  id INTEGER PRIMARY KEY,
  bus_id INTEGER NOT NULL REFERENCES buses (id),
  route_id INTEGER NOT NULL REFERENCES routes (id),
  driver_id INTEGER REFERENCES users (id),
  depart_at INTEGER NOT NULL,
  minutes INTEGER NOT NULL,
  price INTEGER NOT NULL CHECK (price > 0),
  upper_price INTEGER NOT NULL CHECK (upper_price > 0),
  status TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled', 'running', 'done', 'cancelled'))
);
CREATE INDEX trips_search ON trips (route_id, depart_at);
CREATE INDEX trips_bus ON trips (bus_id, depart_at);
CREATE INDEX trips_driver ON trips (driver_id, depart_at);
CREATE INDEX trips_status ON trips (status, depart_at);

CREATE TABLE bookings (
  id INTEGER PRIMARY KEY,
  pnr TEXT NOT NULL UNIQUE,
  trip_id INTEGER NOT NULL REFERENCES trips (id),
  user_id INTEGER NOT NULL REFERENCES users (id),
  status TEXT NOT NULL CHECK (status IN ('held', 'checking', 'confirmed', 'cancelled', 'expired')),
  board INTEGER NOT NULL,
  "drop" INTEGER NOT NULL,
  phone TEXT NOT NULL,
  email TEXT NOT NULL,
  flexi INTEGER NOT NULL,
  dinner INTEGER NOT NULL,
  base INTEGER NOT NULL,
  gst INTEGER NOT NULL,
  total INTEGER NOT NULL,
  utr TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '',
  hold_until INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  confirmed_at INTEGER,
  refund INTEGER NOT NULL DEFAULT 0,
  refunded_at INTEGER
);
CREATE INDEX bookings_trip ON bookings (trip_id);
CREATE INDEX bookings_user ON bookings (user_id);
CREATE INDEX bookings_status ON bookings (status, hold_until);
-- one payment pays for one booking
CREATE UNIQUE INDEX bookings_utr ON bookings (utr) WHERE utr <> '';

CREATE TABLE seats (
  id INTEGER PRIMARY KEY,
  booking_id INTEGER NOT NULL REFERENCES bookings (id),
  trip_id INTEGER NOT NULL REFERENCES trips (id),
  label TEXT NOT NULL,
  name TEXT NOT NULL,
  age INTEGER NOT NULL,
  gender TEXT NOT NULL,
  fare INTEGER NOT NULL,
  live INTEGER NOT NULL DEFAULT 1,
  boarded INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX seats_booking ON seats (booking_id);
-- the database itself refuses to sell a seat twice
CREATE UNIQUE INDEX seats_once ON seats (trip_id, label) WHERE live = 1;

-- only the latest position is kept, and it goes when the trip ends
CREATE TABLE positions (
  trip_id INTEGER PRIMARY KEY REFERENCES trips (id),
  lat REAL NOT NULL,
  lng REAL NOT NULL,
  speed REAL,
  at INTEGER NOT NULL,
  demo INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE reviews (
  booking_id INTEGER PRIMARY KEY REFERENCES bookings (id),
  bus_id INTEGER NOT NULL REFERENCES buses (id),
  stars INTEGER NOT NULL CHECK (stars BETWEEN 1 AND 5),
  at INTEGER NOT NULL
);
CREATE INDEX reviews_bus ON reviews (bus_id);

CREATE TABLE jobs (
  id INTEGER PRIMARY KEY,
  bus_id INTEGER NOT NULL REFERENCES buses (id),
  title TEXT NOT NULL,
  blocks INTEGER NOT NULL,
  opened_by TEXT NOT NULL,
  opened_at INTEGER NOT NULL,
  closed_by TEXT,
  closed_at INTEGER
);
CREATE INDEX jobs_bus ON jobs (bus_id);

CREATE TABLE events (
  id INTEGER PRIMARY KEY,
  at INTEGER NOT NULL,
  agency_id INTEGER,
  who TEXT NOT NULL,
  what TEXT NOT NULL
);
CREATE INDEX events_agency ON events (agency_id, id);
