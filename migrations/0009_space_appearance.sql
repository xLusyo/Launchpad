ALTER TABLE project_items ADD COLUMN space_icon TEXT
    CHECK (space_icon IS NULL OR (
        kind = 'space' AND space_icon IN (
            'box', 'layers', 'orbit', 'hexagon', 'component', 'shapes',
            'briefcase', 'house', 'code', 'palette', 'rocket', 'globe',
            'book', 'graduation', 'heart', 'music', 'coffee', 'target'
        )
    ));

ALTER TABLE project_items ADD COLUMN space_color TEXT
    CHECK (space_color IS NULL OR (
        kind = 'space' AND space_color IN (
            'green', 'blue', 'purple', 'orange', 'indigo', 'pink',
            'red', 'cyan', 'lime', 'slate'
        )
    ));
