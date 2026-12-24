import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
	GITHUB_TOKEN: {
		schema: (value) => value || undefined
	},
	PUBLIC_GITHUB_REPO: {
		public: true,
		static: true,
		schema: (value) => value || 'julesgrc0/sandfight'
	}
});
