import { useEffect, useRef, type ReactNode } from 'react'
export function Dialog({
	title,
	children,
	close,
}: {
	title: string
	children: ReactNode
	close: () => void
}) {
	const ref = useRef<HTMLDialogElement>(null)
	useEffect(() => {
		const dialog = ref.current!
		dialog.showModal()
		return () => dialog.close()
	}, [])
	return (
		<dialog
			aria-modal="true"
			aria-label={title}
			ref={ref}
			onCancel={(e) => {
				e.preventDefault()
				close()
			}}
		>
			<h2>{title}</h2>
			{children}
		</dialog>
	)
}
