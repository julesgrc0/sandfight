import { describe, expect, it } from 'vitest';
import { leaveAction } from './leave';

describe('leaveAction', () => {
	it('ignores navigations that stay on the game page', () => {
		expect(leaveAction('link', '/play')).toBe('none');
	});

	it('ignores navigations that already unload the document', () => {
		expect(leaveAction('leave', null)).toBe('none');
	});

	it('cancels links and goto and loads the destination as a document', () => {
		expect(leaveAction('link', '/')).toBe('assign');
		expect(leaveAction('goto', '/')).toBe('assign');
	});

	it('reloads the destination after a history traversal', () => {
		expect(leaveAction('popstate', '/')).toBe('replace');
	});
});
