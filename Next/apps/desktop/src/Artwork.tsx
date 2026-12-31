import { useId } from 'react'
import type { Example } from './bridge/client'

const inks = [
	['#ffa36e', '#c24927', '#512b3a', '#1a2030', '#ffe3aa'],
	['#a1d9e3', '#4d9aad', '#266581', '#172f47', '#f7eaca'],
	['#fec261', '#c56b45', '#7d3b49', '#412b41', '#fff0bb'],
	['#c5c6e8', '#8f8ac3', '#564c93', '#28214c', '#f4e3c2'],
	['#e1dbab', '#9ab795', '#436e6b', '#223f49', '#fff1d8'],
]
const skyline = [34, 66, 54, 94, 58, 50, 72, 29, 53, 70, 42, 37, 56, 86, 44, 59]

export function Artwork({ kind, variant = 0 }: { kind: Example; variant?: number }) {
	const id = useId()
	const city = kind === 'interview'
	const [sky, far, near, ink, light] = inks[city ? 0 : (variant + 1) % inks.length]
	return (
		<svg
			className="art"
			viewBox="0 0 540 278"
			preserveAspectRatio="xMidYMid slice"
			aria-hidden="true"
		>
			<defs>
				<linearGradient id={id + 'sky'} x2="0%" y2="100%">
					<stop stopColor={far} />
					<stop offset=".58" stopColor={sky} />
					<stop offset="1" stopColor={light} />
				</linearGradient>
				<filter id={id + 'texture'}>
					<feTurbulence
						type="fractalNoise"
						baseFrequency=".7"
						numOctaves="3"
						stitchTiles="stitch"
					/>
				</filter>
			</defs>
			<rect width="540" height="278" fill={'url(#' + id + 'sky)'} />
			<circle
				cx={city ? 330 : 142 + (variant % 4) * 72}
				cy={city ? 111 : 100 + (variant % 3) * 15}
				r={city ? 69 : 60}
				fill={light}
			/>
			{city ? (
				<>
					{skyline.map((h, i) => (
						<rect key={i} x={i * 35} width="36" y={205 - h} height={h} fill={far} />
					))}
					<path
						d="M0 130h50v-22h40v29h58v-24h52v46h65v-12h45v38h50v-62h32v29h60v-50h88v180H0"
						fill={near}
					/>
					<path
						d="M0 86L80 54V79L104 74V183H163V151L213 146V209L377 195V174L421 166V93L462 87V55L540 43V280H0"
						fill={ink}
					/>
					<g fill={light}>
						{Array.from({ length: 36 }, (_, i) => (
							<rect
								key={i}
								x={i < 18 ? 5 + (i % 3) * 24 : 477 + (i % 3) * 22}
								y={94 + Math.floor((i % 18) / 3) * 22}
								height="10"
								width="12"
								opacity={i % 7 === 0 ? 1 : 0.13}
							/>
						))}
					</g>
					<path d="M226 278L288 200H309L367 278" fill={far} />
					<path
						d="M257 278L293 200H296L271 278M333 278L301 200H304L346 278"
						fill={light}
					/>
					<g stroke={ink} strokeWidth="2" fill="none">
						<path d="M0 0L295 158L540 20M130 0L297 158L400 0M125 200V63H212M409 190V84H352" />
						<path d="M0 25Q250 200 540 11" />
					</g>
					<rect x="260" y="152" width="69" height="79" rx="10" fill={ink} />
					<rect x="266" y="161" width="57" height="32" rx="3" fill={sky} />
					<rect x="291" y="161" width="5" height="34" fill={ink} />
					<rect x="264" y="199" width="61" height="17" rx="2" fill={far} />
					<circle cx="294" cy="209" r="6" fill={light} />
				</>
			) : (
				<>
					<path
						d="M0 148L84 111L177 158L277 134L342 144L455 78L540 108V230H0"
						fill={far}
					/>
					<path d="M0 116L145 158L214 172L378 128L455 137L540 104V207H0" fill={near} />
					<path d="M0 164H540V280H0" fill={sky} />
					{Array.from({ length: 35 }, (_, i) => (
						<rect
							key={i}
							x={((i * 89) % 510) - 18}
							y={169 + ((i * 17) % 106)}
							width={30 + ((i * 11) % 90)}
							height={(i % 4) + 1}
							fill={i % 2 ? near : light}
							opacity=".7"
						/>
					))}
					<path
						d="M0 206L85 189L196 229L273 279H0M540 162L470 164L356 195L300 240L228 278H540"
						fill={ink}
					/>
					<g transform={'translate(' + (variant % 3) * 13 + ',0)'}>
						<path d="M383 194L393 90H413L424 190Z" fill={light} />
						<path d="M403 91H413L424 190H405" fill={far} />
						<path d="M390 123H417L419 141H388" fill="#ec6436" />
						<path
							d="M388 96H418V91H414V76H392V91H388M386 76L403 62L420 76"
							fill={ink}
						/>
						<path d="M396 79H410V90H396" fill={light} />
						<path d="M338 163H378V190H338" fill={light} />
						<path d="M330 164L358 146L385 164" fill="#ec6436" />
					</g>
					<path d="M226 192L247 184L241 194H221L214 188M231 183V148L213 183" fill={ink} />
					<path
						d="M249 65q10 -4 16 6q6 -10 17 -8M288 48q8 -3 13 4q6 -7 14 -5"
						fill="none"
						stroke={ink}
						strokeWidth="2"
					/>
				</>
			)}
			<rect
				width="540"
				height="278"
				filter={'url(#' + id + 'texture)'}
				opacity=".15"
				style={{ mixBlendMode: 'overlay' }}
			/>
		</svg>
	)
}
