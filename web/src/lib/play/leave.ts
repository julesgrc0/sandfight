export type LeaveAction = 'none' | 'assign' | 'replace';

export function leaveAction(type: string, destinationRouteId: string | null): LeaveAction {
	if (type === 'leave' || destinationRouteId === '/play') return 'none';
	return type === 'popstate' ? 'replace' : 'assign';
}
