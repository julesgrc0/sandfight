import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
	PUBLIC_SITE_URL: {
		public: true,
		static: true,
		schema: (value) => value || 'https://sandfight.app'
	},
	GITHUB_TOKEN: {
		schema: (value) => value || undefined
	},
	PUBLIC_GITHUB_REPO: {
		public: true,
		static: true,
		schema: (value) => value || 'julesgrc0/sandfight'
	}
});
