-- Which 3D model the bus is; the server checks the word.
ALTER TABLE buses ADD COLUMN body TEXT NOT NULL DEFAULT 'tourer';
