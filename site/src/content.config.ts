import { defineCollection } from 'astro:content';
import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';

// Starlight will not build without a `docs` collection wired to its loader and
// schema. This file is required by the framework and is not optional.
export const collections = {
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
};
