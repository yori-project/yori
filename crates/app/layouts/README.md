# Window layouts

The app embeds Yori's default layout and the references it puts in the
person's layouts folder. To add a field, define where the reader takes it,
how it is placed, and what it means when left out. Extend the schema rules
and the agreement tests in the layout reader's tests, and give an example
in the guide. No field can run a program or open an address.

Run `just layout-schema` to regenerate the JSON Schema. Once a pair has
shipped, give both files a new number when either changes. Update the
embedded paths and the default layout's schema reference together.
